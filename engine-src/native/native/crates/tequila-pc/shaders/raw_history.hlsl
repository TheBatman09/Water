// Max Ray Tracing (Beer RR): the light of solid things' reflections, gathered over pictures (src/render/raw.rs, `LARP_RR_RAW_HISTORY`). Water's.
// It takes the place of the history that the engine keeps without Max Ray Tracing. It runs twice behind raw_energy.hlsl: once to gather, where the
// light of now is only read, and once (LAY) to lay what was gathered into the engine's targets.
//
//   dxc -T cs_6_0 -E main -Fo raw_history.dxil raw_history.hlsl
#define HALF_RAYS 1u
#define TWO 2u
#define COUNTED 4u
#define PAST 8u
#define DISTANCES 16u
#define LAY 32u
#define SHOW 64u

cbuffer Set : register(b0) {
    uint width;
    uint height;
    uint flags;
    /// So many pictures count at the most.
    uint most;
    float3 right;
    float scale_x;
    float3 up;
    float scale_y;
    float3 back;
    float depth_bias;
    // From this camera's space to that of the picture before.
    float4 old_right;
    float4 old_up;
    float4 old_back;
    float2 old_lens;
    float depth_scale;
    /// How much of the grain that is left is evened out when it is laid (0 to 1).
    float smooth;
};
Texture2D<float4> material : register(t0);
Texture2D<float> depth_in : register(t1);
Texture2D<uint> rays : register(t2);
Texture2D<float2> far_in : register(t3);
// A texel: red and green; blue, how many pictures (in quarters) and how uneven the light is around here (its spread over its mean); the surface as `material` has it; how far it is, and the scale of its light (log2).
Texture2D<uint4> past : register(t4);
Texture2D<uint4> gathered : register(t5);
ByteAddressBuffer scales_buf : register(t6);
ByteAddressBuffer engine_groups : register(t7);
RWTexture2D<uint> lit : register(u0);
RWTexture2D<uint> second_lit : register(u1);
RWTexture2D<uint4> gather : register(u2);

static const float3 LUMA = float3(0.2125, 0.7154, 0.0721);
#define SIDE 14
groupshared float4 tile_light[SIDE * SIDE]; // and how bright; less than nought: no ray
groupshared uint tile_face[SIDE * SIDE];
groupshared uint tile_kind[SIDE * SIDE];

uint pack_title_rgb9e5(float3 color) {
    color = float3(color.r > 0.0 ? min(color.r, 65408.0) : 0.0,
                   color.g > 0.0 ? min(color.g, 65408.0) : 0.0,
                   color.b > 0.0 ? min(color.b, 65408.0) : 0.0);
    float peak = max(asfloat(0x37800000u), max(color.r, max(color.g, color.b)));
    uint bias_bits = (asuint(peak) + 0x07804000u) & 0x7f800000u;
    precise float3 mantissa = color + asfloat(bias_bits);
    uint3 m = asuint(mantissa) & 511u;
    uint exponent = (bias_bits << 4u) + 0x10000000u;
    return m.r | (m.g << 9u) | (m.b << 18u) | exponent;
}

float3 unpack_rgb9e5(uint v) {
    return float3(v & 511u, (v >> 9u) & 511u, (v >> 18u) & 511u) * exp2(float(v >> 27u) - 24.0);
}

float3 decode_normal(uint p) {
    float2 o = float2(p & 0xfffu, (p >> 12) & 0xfffu) * (2.0 / 4095.0) - 1.0;
    float z = 1.0 - abs(o.x) - abs(o.y);
    float t = saturate(-z);
    o.x += (o.x >= 0.0) ? -t : t;
    o.y += (o.y >= 0.0) ? -t : t;
    return normalize(float3(o.x, o.y, z));
}

uint face_at(uint2 p) {
    uint4 b = uint4(saturate(material[p]) * 255.0 + 0.5);
    return b.r | (b.g << 8) | (b.b << 16) | (b.a << 24);
}

float count_of(uint word) {
    return float((word >> 16) & 255u) / 4.0;
}

float uneven_of(uint word) {
    return float(word >> 24) / 16.0;
}

float rough_of(uint face) {
    return float(face >> 24) / 255.0;
}

// What is told apart: how far the roughness may differ, and how much two normals have to agree. Brushed, ribbed or embossed metal faces another way in
// every pixel, and in every picture too as the camera's place in the pixel changes: with one measure for all it would be like nothing around it, nor like
// itself a picture ago. So a surface may differ from itself by as much as it does from one pixel to the next.
static const float2 EVEN = float2(0.1, 0.9);

float2 loosened(float2 limits, uint face, float3 n, float rough) {
    return float2(max(limits.x, min(abs(rough_of(face) - rough) + 0.05, 0.3)), min(limits.y, max(dot(decode_normal(face), n) - 0.1, 0.5)));
}

bool alike(uint face, float3 n, float rough, float2 limits) {
    return abs(rough_of(face) - rough) <= limits.x && dot(decode_normal(face), n) >= limits.y;
}

// Satin and matte things have a ray in some pixels and the light of a probe in the others, by a throw of dice in every pixel and picture
// (CS_GenerateMaterialMasks). What evened that out is gone with Max Ray Tracing. So the light of both is gathered, where both are.
#define NOTHING 0u
#define RAY 1u
#define PROBE 2u
uint kind_of(uint2 p) {
    uint word = rays[(flags & HALF_RAYS) != 0u ? p >> 1 : p];
    return word == 0xffffffffu ? PROBE : (word & 0x20000000u) == 0u ? RAY : NOTHING;
}

float distance_of(float depth) {
    float z = depth_scale / (depth + depth_bias);
    return depth > 0.0 && isfinite(z) && z > 0.0 ? z : 0.0;
}

float2 ndc_of(float2 p) {
    return (p + 0.5) / float2(width, height) * float2(2.0, -2.0) + float2(-1.0, 1.0);
}

float3 to_old(float4 v) {
    return float3(dot(old_right, v), dot(old_up, v), dot(old_back, v));
}

// Where in the picture before a place in its camera's space was; false: behind it.
bool place(float3 there, out float2 at) {
    at = 0.0;
    if (!(there.z < -0.0001)) return false;
    at = (there.xy * old_lens / -there.z * float2(0.5, -0.5) + 0.5) * float2(width, height) - 0.5;
    // (What stands still is not smeared by the last digits.)
    at = all(abs(at - round(at)) < 0.02) ? round(at) : at;
    return all(isfinite(at));
}

float3 light_of(uint4 h) {
    return float3(f16tof32(h.x), f16tof32(h.x >> 16), f16tof32(h.y));
}

// What is left of the grain stands nearly still, and Ray Reconstruction takes it for something that is there. So it is evened out with the pixels
// alike around, as far as they differ by no more than so many pictures leave: what differs by more is what is mirrored. The history keeps it as it was.
float3 evened(uint2 p, uint4 h, float count) {
    float3 own = light_of(h);
    float z = f16tof32(h.w);
    float3 n = decode_normal(h.z);
    float rough = rough_of(h.z);
    float2 limits = EVEN;
    [loop] for (int c = 0; c < 9; ++c) {
        int2 q = clamp(int2(p) + int2(c % 3, c / 3) - 1, 0, int2(width, height) - 1);
        uint4 o = gathered[q];
        if (count_of(o.y) > 0.0 && abs(f16tof32(o.w) - z) <= 0.02 + 0.1 * z) limits = loosened(limits, o.z, n, rough);
    }
    float4 near[49]; // and its weight by place alone; 0: another thing
    float2 around = 0.0;
    [loop] for (int i = 0; i < 49; ++i) {
        int2 by = int2(i % 7, i / 7) - 3;
        int2 q = int2(p) + by;
        near[i] = 0.0;
        if (any(q < 0) || any(q >= int2(width, height))) continue;
        uint4 o = gathered[q];
        float oz = f16tof32(o.w);
        if (count_of(o.y) <= 0.0 || abs(oz - z) > 0.02 + 0.1 * z || !alike(o.z, n, rough, limits)) continue;
        near[i] = float4(light_of(o), exp(-float(dot(by, by)) / 6.48));
        if (all(abs(by) <= 1)) around += float((2 - abs(by.x)) * (2 - abs(by.y))) * float2(1.0, dot(near[i].rgb, LUMA));
    }
    float middle = around.x > 0.0 ? around.y / around.x : 0.0;
    float grain = 2.0 * smooth * uneven_of(h.y) * middle / sqrt(count);
    if (!(grain > 0.0)) return own;
    float4 sum = 0.0;
    [loop] for (int j = 0; j < 49; ++j) {
        float off = (dot(near[j].rgb, LUMA) - middle) / grain;
        sum += near[j].w * exp(-0.5 * min(off * off, 100.0)) * float4(near[j].rgb, 1.0);
    }
    return sum.a > 1e-6 ? lerp(own, sum.rgb / sum.a, saturate(2.0 * smooth)) : own;
}

void lay(uint2 p) {
    uint4 h = gathered[p];
    float count = count_of(h.y);
    if (count <= 0.0 || kind_of(p) == NOTHING) return;
    float3 light = light_of(h);
    [branch] if (smooth > 0.0) light = evened(p, h, count);
    if ((flags & SHOW) != 0u) {
        // Green: as many pictures as may count; yellow: a few. Red: nothing of the picture before fits here. Blue: there is no picture before.
        float full = saturate((count - 1.0) / max(float(most) - 1.0, 1.0));
        float3 colour = count > 1.25 ? float3(1.0 - full, 0.5 + 0.5 * full, 0.0) : float3(1.0, 0.0, 0.0);
        light = (dot(light, LUMA) * 2.0) * ((flags & PAST) != 0u ? colour : float3(0.0, 0.0, 1.0));
        // The right half: one even light for every 64 by 64 pixels. Grain that is still seen there does not come from this light.
        if (p.x >= width / 2u) {
            float2 even = 0.0;
            [loop] for (uint i = 0u; i < 64u; ++i) {
                uint2 q = (p & ~63u) + uint2(i % 8u, i / 8u) * 8u + 4u;
                if (any(q >= uint2(width, height))) continue;
                uint4 o = gathered[q];
                if (count_of(o.y) > 0.0) even += float2(dot(light_of(o), LUMA), 1.0);
            }
            light = even.y > 0.0 ? even.x / even.y : 0.0;
        }
    }
    uint word = pack_title_rgb9e5(light);
    lit[p] = word;
    if ((flags & TWO) != 0u) second_lit[p] = word;
}

[numthreads(8, 8, 1)]
void main(uint3 gid : SV_GroupID, uint3 gtid : SV_GroupThreadID, uint3 id : SV_DispatchThreadID, uint index : SV_GroupIndex) {
    uint2 p = id.xy;
    bool inside = all(p < uint2(width, height));
    bool nothing = (flags & COUNTED) != 0u && any(engine_groups.Load3(0u) == 0u);
    if ((flags & LAY) != 0u) {
        if (inside && !nothing) lay(p);
        return;
    }
    int2 base = int2(gid.xy) * 8 - 3;
    for (uint i = index; i < SIDE * SIDE; i += 64u) {
        int2 q = base + int2(i % SIDE, i / SIDE);
        float4 light = float4(0.0, 0.0, 0.0, -1.0);
        uint face = 0u;
        uint kind = NOTHING;
        if (all(q >= 0) && all(q < int2(width, height))) {
            face = face_at(q);
            kind = kind_of(q);
            if (kind != NOTHING) {
                light.rgb = unpack_rgb9e5(lit[q]);
                light.a = dot(light.rgb, LUMA);
            }
        }
        tile_light[i] = light;
        tile_face[i] = face;
        tile_kind[i] = kind;
    }
    GroupMemoryBarrierWithGroupSync();
    if (!inside) return;

    float z = distance_of(depth_in[p]);
    float out_scale = asfloat(scales_buf.Load(4u));
    if (nothing || z == 0.0 || !(isfinite(out_scale) && out_scale > 0.0)) {
        gather[p] = 0u;
        return;
    }
    // (As it is kept, so that a scale that stays the same is the same to the bit.)
    uint scale_bits = f32tof16(log2(out_scale));
    int middle = int(gtid.y + 3u) * SIDE + int(gtid.x) + 3;
    uint face = tile_face[middle];
    float3 n = decode_normal(face);
    float rough = rough_of(face);

    int x, y;
    float2 limits = EVEN;
    [loop] for (y = -1; y <= 1; ++y) {
        [loop] for (x = -1; x <= 1; ++x) {
            if (all(int2(p) + int2(x, y) >= 0) && all(int2(p) + int2(x, y) < int2(width, height))) limits = loosened(limits, tile_face[middle + y * SIDE + x], n, rough);
        }
    }

    // Whether there are rays and probes around here, on the same thing.
    uint kinds = NOTHING;
    [loop] for (y = -3; y <= 3; ++y) {
        [loop] for (x = -3; x <= 3; ++x) {
            int at = middle + y * SIDE + x;
            if (alike(tile_face[at], n, rough, limits)) kinds |= tile_kind[at];
        }
    }
    bool mixed = kinds == (RAY | PROBE);

    // How bright it is around here now, and how uneven.
    float3 sums = 0.0;
    [loop] for (y = -3; y <= 3; ++y) {
        [loop] for (x = -3; x <= 3; ++x) {
            int at = middle + y * SIDE + x;
            float bright = tile_light[at].a;
            if (bright >= 0.0 && (mixed || tile_kind[at] == RAY) && alike(tile_face[at], n, rough, limits)) sums += float3(1.0, bright, bright * bright);
        }
    }

    float mean = sums.x > 0.0 ? sums.y / sums.x : 0.0;
    float spread = sums.x > 0.0 ? sqrt(max(sums.z / sums.x - mean * mean, 0.0)) : 0.0;
    float uneven_now = mean > 0.0 ? min(spread / mean, 15.0) : 0.0;

    float3 light = 0.0;
    float count = 0.0;
    float uneven = 0.0;
    float speed = 0.0;
    [branch] if ((flags & PAST) != 0u) {
        float3 ray = float3(ndc_of(p) / float2(scale_x, scale_y), -1.0);
        // What a flat mirror shows moves as if it lay behind the mirror, as far as the ray went; on what is bent or rough it goes with the surface.
        float near = rcp(z);
        float k = near;
        [branch] if ((flags & DISTANCES) != 0u) {
            float flat = 1.0;
            const int2 cross[4] = { int2(-2, 0), int2(2, 0), int2(0, -2), int2(0, 2) };
            [loop] for (uint c = 0u; c < 4u; ++c) {
                uint other = tile_face[middle + cross[c].y * SIDE + cross[c].x];
                if (alike(other, n, rough, limits)) flat = min(flat, dot(decode_normal(other), n));
            }
            float mirror = smoothstep(0.98, 0.998, flat) * (1.0 - saturate((rough - 0.45) / 0.2));
            float along = length(ray);
            float sum = 0.0;
            float found = 0.0;
            [loop] for (y = -1; y <= 1; ++y) {
                [loop] for (x = -1; x <= 1; ++x) {
                    int2 q = int2(p) + int2(x, y);
                    if (any(q < 0) || any(q >= int2(width, height)) || !alike(tile_face[middle + y * SIDE + x], n, rough, limits)) continue;
                    float far = far_in[q].x;
                    if (!isfinite(far) || far == 0.0) continue;
                    sum += far < 0.0 || far >= 65504.0 ? 0.0 : rcp(z + far / along);
                    found += 1.0;
                }
            }
            if (found > 0.0) k = lerp(near, sum / found, mirror);
        }
        float2 at;
        float3 surface = to_old(float4(ray * z, 1.0));
        float3 facing = to_old(float4(dot(n, right), dot(n, up), dot(n, back), 0.0));
        float scale = f16tof32(scale_bits);
        // (Where that is not found nothing stands in for it: what the surface itself had is another place's reflection, and trails.)
        [branch] if (place(to_old(float4(ray, k)), at)) {
            speed = length(at - float2(p));
            float2 part = frac(at);
            int2 corner = int2(floor(clamp(at, -2.0, 65536.0)));
            float weight = 0.0;
            [loop] for (uint t = 0u; t < 4u; ++t) {
                int2 one = int2(t & 1u, t >> 1);
                int2 q = corner + one;
                float w = (one.x != 0 ? part.x : 1.0 - part.x) * (one.y != 0 ? part.y : 1.0 - part.y);
                if (w <= 0.0 || any(q < 0) || any(q >= int2(width, height))) continue;
                uint4 h = past[q];
                float hz = f16tof32(h.w);
                float n_h = count_of(h.y);
                if (!(hz > 0.0) || !(n_h > 0.0) || !alike(h.z, n, rough, limits)) continue;
                // It has to lie in the plane of this one.
                float3 was = float3(ndc_of(q) / old_lens, -1.0) * hz;
                if (abs(dot(was - surface, facing)) > 0.02 + 0.03 * z) continue;
                light += w * exp2(scale - f16tof32(h.w >> 16)) * float3(f16tof32(h.x), f16tof32(h.x >> 16), f16tof32(h.y));
                count += w * n_h;
                uneven += w * uneven_of(h.y);
                weight += w;
            }
            if (weight > 0.1 && all(isfinite(light))) {
                light /= weight;
                count /= weight;
                uneven /= weight;
            } else {
                light = 0.0;
                count = 0.0;
                uneven = 0.0;
            }
        }
        // What no longer fits what is seen around here goes, but not at once. Where few rays meet a bright light, none doing so for a picture is
        // no change: there it goes with its age alone.
        float bright = dot(light, LUMA);
        if (sums.x > 0.0 && bright > 0.0) {
            // (A few pixels do not say what is usual here.)
            float gone = 0.25 / (1.0 + uneven * uneven) * saturate((sums.x - 1.0) / 8.0);
            light *= lerp(bright, clamp(bright, mean - spread, mean + spread), gone) / bright;
        }
    }
    uneven = count > 0.0 ? (mean > 0.0 ? lerp(uneven, uneven_now, 0.125) : uneven) : uneven_now;
    // The faster it moves, the less the past is worth. (More of it left trails, and no less grain that a player could see.)
    count = min(count, max(float(most) / (1.0 + 0.25 * speed), 1.0));
    float4 own = tile_light[middle];
    // (A probe's light alone stays as it is, unless rays were gathered here before.)
    uint own_kind = tile_kind[middle];
    if (own.a >= 0.0 && (own_kind == RAY || mixed || count > 0.0)) {
        count = min(count, float(most) - 1.0) + 1.0;
        light = lerp(light, own.rgb, rcp(count));
    }
    uint3 half_light = f32tof16(min(light, 65000.0));
    gather[p] = uint4(half_light.r | (half_light.g << 16), half_light.b | (min(uint(count * 4.0 + 0.5), 255u) << 16) | (min(uint(uneven * 16.0 + 0.5), 255u) << 24), face, f32tof16(z) | (scale_bits << 16));
}
