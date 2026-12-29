cbuffer P : register(b0) {
    float4 r;  // rect, px
    float4 b;  // offset into the backdrop, its size
    float4 c;  // colour, opacity
    float4 m;  // radius, mode, fade, 1 with a backdrop
    float4 g;  // refraction px, edge depth px, dispersion, highlight
    float4 l;  // light direction, frost, tint
    float4 s;  // saturation, brightness, shadow, shadow size px
    float4 z;  // border, pixels per dip
};
Texture2D soft : register(t0);
SamplerState sm : register(s0);

float4 vs(uint i : SV_VertexID) : SV_Position {
    float2 p = float2((i << 1) & 2, i & 2);
    return float4(p * float2(2, -2) + float2(-1, 1), 0, 1);
}

float sd(float2 p, float2 h, float k) {
    float2 q = abs(p) - h + k;
    return length(max(q, 0)) + min(max(q.x, q.y), 0) - k;
}

float hash(float2 p) {
    float3 q = frac(p.xyx * .1031);
    q += dot(q, q.yzx + 33.33);
    return frac((q.x + q.y) * q.z);
}

float3 look(float2 p) {
    return soft.SampleLevel(sm, (p + b.xy) / b.zw, 0).rgb;
}

float4 ps(float4 sp : SV_Position) : SV_Target {
    float2 h = r.zw * .5, p = sp.xy - r.xy - h;
    float k = min(m.x, min(h.x, h.y)), d = sd(p, h, k), u = z.y;

    float sh = 0;
    if (s.z > 0) {
        float x = saturate(1 - max(sd(p - float2(0, s.w * .22), h, k), 0) / (s.w * .78));
        sh = s.z * x * x * x;
    }
    float cov = saturate(.5 - d);
    if (cov <= 0) return float4(0, 0, 0, sh * m.z);

    float n = hash(sp.xy) - .5, a = 1;
    float3 o;
    float2 e = float2(.5, 0);
    float2 nr = float2(sd(p + e.xy, h, k) - sd(p - e.xy, h, k), sd(p + e.yx, h, k) - sd(p - e.yx, h, k));
    nr = nr / max(length(nr), 1e-4);
    float t = saturate(1 + d / max(g.y, 1));
    bool lens = m.y > 1.5;

    if (m.w > .5) {
        if (lens) {
            // a round rim: the closer to the edge, the further inwards the picture comes from
            float bend = 1 - sqrt(saturate(1 - t * t));
            float2 j = float2(n, hash(sp.yx + 17.3) - .5) * l.z * 26 * u;
            float2 off = -nr * bend * g.x * 2.2 + j;
            o = float3(look(sp.xy + off * (1 - g.z * .5)).r, look(sp.xy + off).g, look(sp.xy + off * (1 + g.z * .5)).b);
        } else o = look(sp.xy);
        float y = dot(o, float3(.2126, .7152, .0722));
        o = saturate(lerp(y.xxx, o, s.x) * s.y);
        if (lens) o *= lerp(1, c.rgb / max(max(c.r, max(c.g, c.b)), .05), l.w);
        o = lerp(o, c.rgb, c.a);
    } else {
        // the system's live blur shows through from behind the window
        a = lens ? saturate(c.a + l.w * .3) : c.a;
        o = c.rgb;
    }

    float hl = 0;
    if (lens) {
        o = lerp(o, 1, l.z * .08);
        float f = dot(nr, l.xy);
        float rim = smoothstep(-2.4 * u, -.7 * u, d);
        hl = rim * g.w * (.12 + .8 * pow(abs(f), 3)) + pow(t, 4) * g.w * (.03 + .16 * saturate(f));
        o *= 1 - pow(t, 3) * .14 * saturate(-f);
    } else {
        if (m.y > .5) o += n * .03;
        float dark = step(dot(c.rgb, float3(.3, .59, .11)), .55);
        hl = smoothstep(-1.4 * u, -.6 * u, d) * z.x * (dark > .5 ? .28 : -.22);
    }
    o += n / 255;
    float3 q = saturate(o) * a;
    q = hl >= 0 ? q + (1 - q) * saturate(hl) : q * (1 + hl);
    a = saturate(a + abs(hl) * (1 - a));
    return float4(q * cov, a * cov + sh * (1 - cov)) * m.z;
}
