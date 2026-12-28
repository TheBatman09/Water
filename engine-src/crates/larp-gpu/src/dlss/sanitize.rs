//! Clean copies of the colour and the motion vectors DLSS and Ray Reconstruction
//! read. A NaN or an infinity in either is spread by DLSS over its block and
//! kept in its history: it shows as small black squares that fade over a few
//! frames (near the sun, on car paint, on glass). The title's own textures are
//! never written: a pooled float texture of the same format gets every texel of
//! the render area, with each non-finite component replaced by 0 (and, for the
//! colour, each negative one by 0), and DLSS reads that copy instead.
//!
//! A broken colour takes the mean of the finite ones around it instead: black,
//! in a bright place, is a dark dot that DLSS keeps. A motion vector has no such
//! mean (the ones around it can be of another object) and stays 0.
//!
//! Only float formats are copied; a unorm input cannot hold a NaN and is passed
//! through. `LARP_DLSS_SANITIZE=0` binds the title's textures as before.
//!
//! From Tequila v0.4.3 and v0.6.0 (GPL-3.0-or-later). Here for DLSS Super
//! Resolution alone; Ray Reconstruction keeps its own inputs.

use std::ffi::c_void;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::sync::{Mutex, OnceLock};

use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::core::{Interface, s};

const GROUP: u32 = 8;
const RING: usize = 2;
const HEAPS: usize = 32;
const VIEWS: u32 = 2;
const REST: D3D12_RESOURCE_STATES = D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE;
const NON_NEGATIVE: u32 = 1;
/// A broken colour takes the mean of those around it.
const FILL: u32 = 2;

const ROOT: &str = "RootConstants(num32BitConstants=3, b0), DescriptorTable(SRV(t0, numDescriptors=1), UAV(u0, numDescriptors=1))";

const SOURCE: &str = r#"
cbuffer Constants : register(b0)
{
    uint width;
    uint height;
    uint flags;
};
Texture2D<float4> source_in : register(t0);
RWTexture2D<float4> clean_out : register(u0);

float clean(float v, bool non_negative)
{
    if (!isfinite(v))
        return 0.0;
    return non_negative ? max(v, 0.0) : v;
}

// What stands in for the broken colour at `at`: the mean of the finite ones
// around it, one texel away, else two, else four; 0 where all of them are
// broken. The brightest of three or more is left out, so a lone spark beside it
// is not made wider; it never goes into the sum, where it would round the
// colours of a dark place away. `size` texels of `from` are in use.
float3 larp_around(Texture2D<float4> from, int2 at, int2 size)
{
    float4 sum = 0.0;
    [loop] for (int reach = 1; reach <= 4 && sum.w == 0.0; reach *= 2)
    {
        float3 top = 0.0;
        [loop] for (uint i = 0; i < 9; i++)
        {
            int2 beside = at + reach * (int2(i % 3, i / 3) - 1);
            if (all(beside >= 0) && all(beside < size))
            {
                float3 v = from.Load(int3(beside, 0)).rgb;
                if (all(isfinite(v)))
                {
                    v = max(v, 0.0);
                    bool brighter = dot(v, 1.0) > dot(top, 1.0);
                    sum += float4(brighter ? top : v, 1.0);
                    top = brighter ? v : top;
                }
            }
        }
        sum += sum.w > 2.0 ? float4(0.0, 0.0, 0.0, -1.0) : float4(top, 0.0);
    }
    return sum.rgb / max(sum.w, 1.0);
}

// The texel at `at`; with `fill`, a broken colour takes those around it.
float4 larp_texel(Texture2D<float4> from, int2 at, int2 size, bool fill)
{
    float4 v = from.Load(int3(at, 0));
    [branch] if (fill && !all(isfinite(v.rgb)))
        v.rgb = larp_around(from, at, size);
    return v;
}

[RootSignature(LARP_SANITIZE_ROOT)]
[numthreads(8, 8, 1)]
void larp_dlss_sanitize(uint3 id : SV_DispatchThreadID)
{
    if (id.x >= width || id.y >= height)
        return;
    bool non_negative = (flags & 1u) != 0u;
    float4 v = larp_texel(source_in, int2(id.xy), int2(width, height), (flags & 2u) != 0u);
    clean_out[id.xy] = float4(clean(v.x, non_negative), clean(v.y, non_negative),
                              clean(v.z, non_negative), clean(v.w, non_negative));
}
"#;

/// What is cleaned: the colour (no negatives) or the motion vectors (signed).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Kind {
    Color,
    Vectors,
}


/// A switch that is on unless it says `0`, `off`, `false` or `no`.
pub(super) fn on_unless_told(name: &str) -> bool {
    told(std::env::var(name).ok().as_deref())
}

fn told(value: Option<&str>) -> bool {
    !value.is_some_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "0" | "off" | "false" | "no"))
}

/// Whether the copies are made (`LARP_DLSS_SANITIZE`, default on).
pub(super) fn enabled() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        let on = on_unless_told("LARP_DLSS_SANITIZE");
        tracing::info!(on, "DLSS: non-finite colour and motion vectors are cleaned before DLSS (LARP_DLSS_SANITIZE)");
        on
    })
}

fn flags(kind: Kind) -> u32 {
    match kind {
        Kind::Color => NON_NEGATIVE | FILL,
        Kind::Vectors => 0,
    }
}

fn source() -> String {
    format!("#define LARP_SANITIZE_ROOT \"{ROOT}\"\n{SOURCE}")
}

pub(super) struct Pass {
    pub(super) root: ID3D12RootSignature,
    pub(super) pso: ID3D12PipelineState,
}
// SAFETY: D3D12 objects are free-threaded.
unsafe impl Send for Pass {}
// SAFETY: as above.
unsafe impl Sync for Pass {}

static MADE: OnceLock<Option<Pass>> = OnceLock::new();

fn make_for_device(device: &ID3D12Device) -> Option<Pass> {
    let code = match crate::host::compile(&source(), s!("larp_dlss_sanitize"), s!("cs_5_1")) {
        Ok(code) => code,
        Err(e) => {
            tracing::warn!(error = %e, "DLSS: input cleaning shader did not compile; inputs are bound as they are");
            return None;
        }
    };
    make_pass(device, &code)
}

/// A compute pass of `code`, which has its root signature in it.
pub(super) fn make_pass(device: &ID3D12Device, code: &[u8]) -> Option<Pass> {
    // SAFETY: bytecode contains its root signature.
    let made = unsafe {
        device.CreateRootSignature::<ID3D12RootSignature>(0, code).and_then(|root| {
            let desc = D3D12_COMPUTE_PIPELINE_STATE_DESC {
                pRootSignature: std::mem::transmute_copy(&root),
                CS: D3D12_SHADER_BYTECODE { pShaderBytecode: code.as_ptr().cast(), BytecodeLength: code.len() },
                ..Default::default()
            };
            let pso = device.CreateComputePipelineState::<ID3D12PipelineState>(&desc)?;
            Ok(Pass { root, pso })
        })
    };
    match made {
        Ok(pass) => Some(pass),
        Err(e) => {
            tracing::warn!(error = %e, "DLSS: input cleaning PSO was not made; inputs are bound as they are");
            None
        }
    }
}

fn pass(device: &ID3D12Device) -> Option<&'static Pass> {
    MADE.get_or_init(|| make_for_device(device)).as_ref()
}

/// The float view format of a texture that can hold a NaN, or `None`.
pub(super) fn float_format(format: DXGI_FORMAT) -> Option<DXGI_FORMAT> {
    Some(match format {
        DXGI_FORMAT_R11G11B10_FLOAT => DXGI_FORMAT_R11G11B10_FLOAT,
        DXGI_FORMAT_R16G16B16A16_TYPELESS | DXGI_FORMAT_R16G16B16A16_FLOAT => DXGI_FORMAT_R16G16B16A16_FLOAT,
        DXGI_FORMAT_R32G32B32A32_TYPELESS | DXGI_FORMAT_R32G32B32A32_FLOAT => DXGI_FORMAT_R32G32B32A32_FLOAT,
        DXGI_FORMAT_R16G16_TYPELESS | DXGI_FORMAT_R16G16_FLOAT => DXGI_FORMAT_R16G16_FLOAT,
        DXGI_FORMAT_R32G32_TYPELESS | DXGI_FORMAT_R32G32_FLOAT => DXGI_FORMAT_R32G32_FLOAT,
        DXGI_FORMAT_R16_TYPELESS | DXGI_FORMAT_R16_FLOAT => DXGI_FORMAT_R16_FLOAT,
        DXGI_FORMAT_R32_TYPELESS | DXGI_FORMAT_R32_FLOAT => DXGI_FORMAT_R32_FLOAT,
        _ => return None,
    })
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Key {
    kind: Kind,
    format: DXGI_FORMAT,
    size: [u32; 2],
}

struct Slot {
    key: Key,
    next: usize,
    textures: Vec<ID3D12Resource>,
}
// SAFETY: D3D12 resources are free-threaded.
unsafe impl Send for Slot {}

static POOL: Mutex<Vec<Slot>> = Mutex::new(Vec::new());
struct Heaps(Vec<ID3D12DescriptorHeap>);
// SAFETY: D3D12 descriptor heaps are free-threaded; slots are handed out round-robin.
unsafe impl Send for Heaps {}
static HEAP_LIST: Mutex<Heaps> = Mutex::new(Heaps(Vec::new()));
static NEXT_HEAP: AtomicUsize = AtomicUsize::new(0);

/// Retires the pooled copies through the host fence (the upscaler context went).
pub(super) fn clear() {
    let old = std::mem::take(&mut *POOL.lock().unwrap_or_else(|e| e.into_inner()));
    if !old.is_empty() {
        crate::host::retire(old);
    }
}

fn make_texture(device: &ID3D12Device, size: [u32; 2], format: DXGI_FORMAT) -> Option<ID3D12Resource> {
    let desc = D3D12_RESOURCE_DESC {
        Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
        Width: u64::from(size[0]),
        Height: size[1],
        DepthOrArraySize: 1,
        MipLevels: 1,
        Format: format,
        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
        Flags: D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS,
        ..Default::default()
    };
    let heap = D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_DEFAULT, ..Default::default() };
    let mut made: Option<ID3D12Resource> = None;
    // SAFETY: plain committed resource creation in REST.
    unsafe { device.CreateCommittedResource(&heap, D3D12_HEAP_FLAG_NONE, &desc, REST, None, &mut made) }.ok()?;
    let made = made?;
    crate::hostmem::committed(crate::hostmem::Pool::Sharpen, &heap, &made);
    Some(made)
}

fn acquire_output(device: &ID3D12Device, key: Key) -> Option<ID3D12Resource> {
    let mut pool = POOL.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(slot) = pool.iter_mut().find(|s| s.key == key) {
        let tex = slot.textures[slot.next % slot.textures.len()].clone();
        slot.next = slot.next.wrapping_add(1);
        return Some(tex);
    }
    // A new size or format for this kind: retire the old copies of the kind.
    let (old, kept): (Vec<Slot>, Vec<Slot>) = std::mem::take(&mut *pool).into_iter().partition(|s| s.key.kind == key.kind);
    *pool = kept;
    if !old.is_empty() {
        crate::host::retire(old);
    }
    let textures = (0..RING).map(|_| make_texture(device, key.size, key.format)).collect::<Option<Vec<_>>>()?;
    let first = textures[0].clone();
    pool.push(Slot { key, next: 1, textures });
    Some(first)
}

pub(super) fn acquire_heap(device: &ID3D12Device) -> Option<ID3D12DescriptorHeap> {
    let mut heaps = HEAP_LIST.lock().unwrap_or_else(|e| e.into_inner());
    while heaps.0.len() < HEAPS {
        // SAFETY: plain shader-visible CBV/SRV/UAV descriptor heap creation.
        let made = unsafe {
            device.CreateDescriptorHeap::<ID3D12DescriptorHeap>(&D3D12_DESCRIPTOR_HEAP_DESC {
                Type: D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV,
                NumDescriptors: VIEWS,
                Flags: D3D12_DESCRIPTOR_HEAP_FLAG_SHADER_VISIBLE,
                NodeMask: 0,
            })
        }
        .ok()?;
        heaps.0.push(made);
    }
    Some(heaps.0[NEXT_HEAP.fetch_add(1, Relaxed) % HEAPS].clone())
}

/// The area cleaned: the render size, inside the source texture.
fn area(render: [u32; 2], source: [u32; 2]) -> [u32; 2] {
    [render[0].min(source[0]), render[1].min(source[1])]
}

/// Records the cleaning of `input` (in `NON_PIXEL_SHADER_RESOURCE`) into a
/// pooled copy left in `NON_PIXEL_SHADER_RESOURCE`, and returns the copy; or
/// `None` (bind `input` as it is) for a format with no NaN, or on any failure.
pub(super) fn record(
    list: &crate::host::HostList,
    state: &mut crate::draw::State,
    input: *mut c_void,
    kind: Kind,
    render: [u32; 2],
) -> Option<*mut c_void> {
    if input.is_null() || render[0] == 0 || render[1] == 0 || !enabled() {
        return None;
    }
    // SAFETY: a live host resource the caller named; borrowed, not released.
    let source = unsafe { ID3D12Resource::from_raw_borrowed(&input) }?;
    // SAFETY: a live D3D12 resource.
    let desc = unsafe { source.GetDesc() };
    if desc.Dimension != D3D12_RESOURCE_DIMENSION_TEXTURE2D
        || desc.SampleDesc.Count != 1
        || desc.Width == 0
        || desc.Width > u64::from(u32::MAX)
        || desc.Height == 0
        || (desc.Flags & D3D12_RESOURCE_FLAG_DENY_SHADER_RESOURCE) != D3D12_RESOURCE_FLAG_NONE
    {
        return None;
    }
    let Some(format) = float_format(desc.Format) else {
        return None;
    };
    let size = [desc.Width as u32, desc.Height];
    let host = crate::host::host()?;
    let device = &host.device;
    let pass = pass(device)?;
    let out = acquire_output(device, Key { kind, format, size })?;
    let heap = acquire_heap(device)?;
    let [width, height] = area(render, size);
    let words: [u32; 3] = [width, height, flags(kind)];
    crate::cardzones::own(list, "layer: DLSS input cleaning");
    list.flush_pending_barriers();
    // SAFETY: an open host list; `source` is in NON_PIXEL_SHADER_RESOURCE (the
    // caller declared that use and the barriers are flushed); `out` rests in REST.
    unsafe {
        let step = device.GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV) as usize;
        let cpu = heap.GetCPUDescriptorHandleForHeapStart();
        let at = |i: usize| D3D12_CPU_DESCRIPTOR_HANDLE { ptr: cpu.ptr + i * step };
        let srv = D3D12_SHADER_RESOURCE_VIEW_DESC {
            Format: format,
            ViewDimension: D3D12_SRV_DIMENSION_TEXTURE2D,
            Shader4ComponentMapping: D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING,
            Anonymous: D3D12_SHADER_RESOURCE_VIEW_DESC_0 {
                Texture2D: D3D12_TEX2D_SRV { MipLevels: 1, ..Default::default() },
            },
        };
        device.CreateShaderResourceView(Some(source), Some(&srv), at(0));
        let uav = D3D12_UNORDERED_ACCESS_VIEW_DESC {
            Format: format,
            ViewDimension: D3D12_UAV_DIMENSION_TEXTURE2D,
            Anonymous: D3D12_UNORDERED_ACCESS_VIEW_DESC_0 { Texture2D: D3D12_TEX2D_UAV { MipSlice: 0, PlaneSlice: 0 } },
        };
        device.CreateUnorderedAccessView(Some(&out), None::<&ID3D12Resource>, Some(&uav), at(1));

        let raw_list = &list.list;
        let ua = D3D12_RESOURCE_STATE_UNORDERED_ACCESS;
        raw_list.ResourceBarrier(&[crate::host::transition(&out, REST, ua)]);
        raw_list.SetDescriptorHeaps(&[Some(heap.clone())]);
        raw_list.SetComputeRootSignature(&pass.root);
        raw_list.SetPipelineState(&pass.pso);
        raw_list.SetComputeRoot32BitConstants(0, words.len() as u32, words.as_ptr().cast(), 0);
        raw_list.SetComputeRootDescriptorTable(1, heap.GetGPUDescriptorHandleForHeapStart());
        raw_list.Dispatch(width.div_ceil(GROUP), height.div_ceil(GROUP), 1);
        raw_list.ResourceBarrier(&[crate::host::transition(&out, ua, REST)]);
    }
    state.after_foreign(list);
    let raw = out.as_raw();
    list.keep(&out);
    list.keep(&heap);
    Some(raw)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitize_shader_compiles() {
        if let Err(e) = crate::host::compile(&source(), s!("larp_dlss_sanitize"), s!("cs_5_1")) {
            panic!("sanitize compile failed: {e}");
        }
    }

    #[test]
    fn only_float_formats_are_copied() {
        assert_eq!(float_format(DXGI_FORMAT_R11G11B10_FLOAT), Some(DXGI_FORMAT_R11G11B10_FLOAT));
        assert_eq!(float_format(DXGI_FORMAT_R16G16B16A16_TYPELESS), Some(DXGI_FORMAT_R16G16B16A16_FLOAT));
        assert_eq!(float_format(DXGI_FORMAT_R16G16_FLOAT), Some(DXGI_FORMAT_R16G16_FLOAT));
        assert_eq!(float_format(DXGI_FORMAT_R8G8B8A8_UNORM), None);
        assert_eq!(float_format(DXGI_FORMAT_R10G10B10A2_UNORM), None);
    }

    #[test]
    fn the_area_stays_inside_the_source() {
        assert_eq!(area([2288, 960], [3440, 1440]), [2288, 960]);
        assert_eq!(area([4000, 2000], [3440, 1440]), [3440, 1440]);
    }

    #[test]
    fn it_is_on_unless_told() {
        assert!(told(None) && told(Some("")) && told(Some("1")));
        assert!(!told(Some("0")) && !told(Some(" OFF ")) && !told(Some("no")));
    }

    /// The software device: the pass asks nothing of a card.
    fn warp_device() -> Option<ID3D12Device> {
        use windows::Win32::Graphics::Direct3D::D3D_FEATURE_LEVEL_11_0;
        use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory1, IDXGIAdapter, IDXGIFactory4};
        let mut device: Option<ID3D12Device> = None;
        // SAFETY: a private software adapter and a live typed out-parameter.
        unsafe {
            let adapter = CreateDXGIFactory1::<IDXGIFactory4>().ok()?.EnumWarpAdapter::<IDXGIAdapter>().ok()?;
            D3D12CreateDevice(&adapter, D3D_FEATURE_LEVEL_11_0, &mut device).ok()?;
        }
        device
    }

    const SIDE: usize = 8;
    type Picture = [[[f32; 4]; SIDE]; SIDE];

    /// `picture` through the pass, as RGBA32F.
    fn cleaned(device: &ID3D12Device, picture: &Picture, flags: u32) -> windows::core::Result<Picture> {
        use std::mem::ManuallyDrop;
        const ROW: usize = 256;
        let pass = make_for_device(device).expect("sanitize pass");
        // SAFETY: every object lives through the blocking fence wait; the
        // buffers hold SIDE rows of ROW bytes, which the copies name.
        unsafe {
            let direct = D3D12_COMMAND_LIST_TYPE_DIRECT;
            let queue: ID3D12CommandQueue =
                device.CreateCommandQueue(&D3D12_COMMAND_QUEUE_DESC { Type: direct, ..Default::default() })?;
            let fence: ID3D12Fence = device.CreateFence(0, D3D12_FENCE_FLAG_NONE)?;
            let allocator: ID3D12CommandAllocator = device.CreateCommandAllocator(direct)?;
            let list: ID3D12GraphicsCommandList = device.CreateCommandList(0, direct, &allocator, None)?;
            let make = |heap, desc: &D3D12_RESOURCE_DESC, state| {
                let heap = D3D12_HEAP_PROPERTIES { Type: heap, ..Default::default() };
                let mut made: Option<ID3D12Resource> = None;
                device
                    .CreateCommittedResource(&heap, D3D12_HEAP_FLAG_NONE, desc, state, None, &mut made)
                    .map(|()| made.expect("a resource"))
            };
            let format = DXGI_FORMAT_R32G32B32A32_FLOAT;
            let texture = D3D12_RESOURCE_DESC {
                Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
                Width: SIDE as u64,
                Height: SIDE as u32,
                DepthOrArraySize: 1,
                MipLevels: 1,
                Format: format,
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                Flags: D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS,
                ..Default::default()
            };
            let bytes = D3D12_RESOURCE_DESC {
                Flags: D3D12_RESOURCE_FLAG_NONE,
                ..crate::poolheap::buffer_desc((ROW * SIDE) as u64)
            };
            let (copied, ua) = (D3D12_RESOURCE_STATE_COPY_DEST, D3D12_RESOURCE_STATE_UNORDERED_ACCESS);
            let source = make(D3D12_HEAP_TYPE_DEFAULT, &texture, copied)?;
            let out = make(D3D12_HEAP_TYPE_DEFAULT, &texture, ua)?;
            let upload = make(D3D12_HEAP_TYPE_UPLOAD, &bytes, D3D12_RESOURCE_STATE_GENERIC_READ)?;
            let back = make(D3D12_HEAP_TYPE_READBACK, &bytes, copied)?;

            let mut data = std::ptr::null_mut();
            upload.Map(0, None, Some(&mut data))?;
            for (y, row) in picture.iter().enumerate() {
                data.cast::<u8>().add(y * ROW).cast::<[[f32; 4]; SIDE]>().write_unaligned(*row);
            }
            upload.Unmap(0, None);

            let copy = |to: &ID3D12Resource, from: &ID3D12Resource, upload: bool| {
                let buffer = |of: &ID3D12Resource| D3D12_TEXTURE_COPY_LOCATION {
                    pResource: ManuallyDrop::new(Some(of.clone())),
                    Type: D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT,
                    Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 {
                        PlacedFootprint: D3D12_PLACED_SUBRESOURCE_FOOTPRINT {
                            Offset: 0,
                            Footprint: D3D12_SUBRESOURCE_FOOTPRINT {
                                Format: format,
                                Width: SIDE as u32,
                                Height: SIDE as u32,
                                Depth: 1,
                                RowPitch: ROW as u32,
                            },
                        },
                    },
                };
                let picture = |of: &ID3D12Resource| D3D12_TEXTURE_COPY_LOCATION {
                    pResource: ManuallyDrop::new(Some(of.clone())),
                    Type: D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
                    Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { SubresourceIndex: 0 },
                };
                let (dst, src) = if upload { (picture(to), buffer(from)) } else { (buffer(to), picture(from)) };
                list.CopyTextureRegion(&dst, 0, 0, 0, &src, None);
                drop(ManuallyDrop::into_inner(dst.pResource));
                drop(ManuallyDrop::into_inner(src.pResource));
            };
            copy(&source, &upload, true);
            list.ResourceBarrier(&[crate::host::transition(&source, copied, REST)]);
            let heap: ID3D12DescriptorHeap = device.CreateDescriptorHeap(&D3D12_DESCRIPTOR_HEAP_DESC {
                Type: D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV,
                NumDescriptors: VIEWS,
                Flags: D3D12_DESCRIPTOR_HEAP_FLAG_SHADER_VISIBLE,
                NodeMask: 0,
            })?;
            let step = device.GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV) as usize;
            let at = heap.GetCPUDescriptorHandleForHeapStart();
            device.CreateShaderResourceView(&source, None, at);
            let next = D3D12_CPU_DESCRIPTOR_HANDLE { ptr: at.ptr + step };
            device.CreateUnorderedAccessView(&out, None::<&ID3D12Resource>, None, next);
            list.SetDescriptorHeaps(&[Some(heap.clone())]);
            list.SetComputeRootSignature(&pass.root);
            list.SetPipelineState(&pass.pso);
            let words = [SIDE as u32, SIDE as u32, flags];
            list.SetComputeRoot32BitConstants(0, words.len() as u32, words.as_ptr().cast(), 0);
            list.SetComputeRootDescriptorTable(1, heap.GetGPUDescriptorHandleForHeapStart());
            list.Dispatch(1, 1, 1);
            list.ResourceBarrier(&[crate::host::transition(&out, ua, D3D12_RESOURCE_STATE_COPY_SOURCE)]);
            copy(&back, &out, false);
            list.Close()?;
            queue.ExecuteCommandLists(&[Some(list.cast()?)]);
            queue.Signal(&fence, 1)?;
            fence.SetEventOnCompletion(1, Default::default())?;

            let mut data = std::ptr::null_mut();
            back.Map(0, None, Some(&mut data))?;
            let read = std::array::from_fn(|y| data.cast::<u8>().add(y * ROW).cast::<[[f32; 4]; SIDE]>().read_unaligned());
            back.Unmap(0, None);
            Ok(read)
        }
    }

    #[test]
    fn a_broken_colour_takes_its_surroundings_and_makes_no_black_dot() {
        let Some(device) = warp_device() else { return };
        let road = [40.0, 30.0, 20.0, 1.0];
        let mut picture: Picture = [[road; SIDE]; SIDE];
        picture[2][2] = [f32::INFINITY, 30.0, 20.0, 1.0];
        // A lone spark beside it.
        picture[2][3] = [65504.0, 65504.0, 65504.0, 1.0];
        picture[0][7] = [f32::NAN; 4];
        picture[5][5] = [-1.0, 30.0, 20.0, 1.0];
        // Three by three: the middle one has no finite neighbour.
        for row in &mut picture[5..8] {
            row[0..3].fill([f32::NAN, 1.0, 1.0, 1.0]);
        }
        let seen = cleaned(&device, &picture, NON_NEGATIVE | FILL).expect("the pass runs");
        assert_eq!(seen[2][2], road, "as bright as the road beside it, not as the spark");
        assert_eq!(seen[0][7], [40.0, 30.0, 20.0, 0.0], "in the corner of the picture");
        assert_eq!(seen[6][1], road, "in the middle of a broken block");
        assert_eq!(seen[5][5], [0.0, 30.0, 20.0, 1.0]);
        assert_eq!(seen[2][3], picture[2][3], "a finite colour passes as it is");
        assert_eq!(seen[4][4], road);
        assert!(seen.iter().flatten().flatten().all(|v| v.is_finite()));

        // Too dark to be left of a sum that had the spark in it.
        let dark = [1.0 / 1024.0, 1.0 / 2048.0, 0.0, 1.0];
        let mut night: Picture = [[dark; SIDE]; SIDE];
        night[2][2] = [f32::NAN, 0.0, 0.0, 1.0];
        night[2][3] = [65504.0, 65504.0, 65504.0, 1.0];
        let seen = cleaned(&device, &night, NON_NEGATIVE | FILL).expect("the pass runs");
        assert_eq!(seen[2][2], dark, "as dark as the road beside it");

        let black = cleaned(&device, &picture, NON_NEGATIVE).expect("the pass runs");
        assert_eq!(black[2][2], [0.0, 30.0, 20.0, 1.0], "with the fill off");

        let nothing = cleaned(&device, &[[[f32::NAN; 4]; SIDE]; SIDE], NON_NEGATIVE | FILL).expect("the pass runs");
        assert_eq!(nothing, [[[0.0; 4]; SIDE]; SIDE], "nothing finite to take");
    }

    #[test]
    fn a_broken_vector_is_still_and_a_negative_one_is_kept() {
        let Some(device) = warp_device() else { return };
        let mut picture: Picture = [[[-3.0, 2.0, 0.0, 0.0]; SIDE]; SIDE];
        picture[3][3] = [f32::NAN, 2.0, 0.0, 0.0];
        let seen = cleaned(&device, &picture, flags(Kind::Vectors)).expect("the pass runs");
        assert_eq!(seen[3][3], [0.0, 2.0, 0.0, 0.0]);
        assert_eq!(seen[3][4], [-3.0, 2.0, 0.0, 0.0]);
    }
}
