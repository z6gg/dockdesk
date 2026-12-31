cbuffer P : register(b0) {
    float4 r;  // rect, px
    float4 b;  // offset into the backdrop, its size
    float4 c;  // colour, opacity
    float4 m;  // radius, mode, fade, 1 with a backdrop
    float4 g;  // refraction px, edge depth px, dispersion, highlight
    float4 l;  // light direction, frost, tint
    float4 s;  // saturation, brightness, shadow, shadow size px
    float4 z;  // outline, pixels per dip, its width, 1 for a color of its own
    float4 o;  // that color
    float4 t;  // a second piece grown together with it, px; or an edge of the screen: where, which, and how wide and deep the curves into it are
    float4 e;  // its radius, 1 when there is one, 2 for an edge, how softly they meet, 1 with the same light all around, 2 for a whole window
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

// how far from the edge of the screen it hangs on
float off(float2 at) {
    return t.y < .5 ? at.x - t.x : t.y < 1.5 ? at.y - t.x : t.y < 2.5 ? t.x - at.x : t.x - at.y;
}

// the outline, with the piece the name is on
float shape(float2 p, float2 h, float k) {
    float d = sd(p, h, k);
    if (e.y < .5) return d;
    if (e.y > 1.5) {
        // like water: the sides run into the edge in a quarter of an ellipse, and the edge itself isn't seen
        float v = off(p + r.xy + h);
        float2 u = max(1 - float2(d, v) / t.zw, 0);
        float n = length(u), n1 = length(u / t.zw);
        return max(n1 > 0 ? (1 - n) * n / n1 : min(d, v), d - t.z);
    }
    float2 q = t.zw * .5;
    float d2 = sd(p + r.xy + h - t.xy - q, q, min(e.x, min(q.x, q.y))), m = max(e.z - abs(d - d2), 0) / e.z;
    // where the two share an edge the joint would swell over it
    float2 at = p + r.xy + h, over = max(min(r.xy, t.xy) - at, at - max(r.xy + r.zw, t.xy + t.zw));
    return max(min(d, d2) - m * m * e.z * .25, max(over.x, over.y));
}

// what throws the shadow; the outline above is only right close to it
float cast(float2 p, float2 h, float k) {
    float d = shape(p, h, k);
    if (e.y < 1.5) return d;
    d = sd(p, h, k);
    float w = length(max(float2(d - t.z, off(p + r.xy + h)), 0)), n = 1.17 * min(t.z, t.w), m = max(n - abs(d - w), 0);
    return min(d, w) - m * m / (4 * n);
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
    float k = min(m.x, min(h.x, h.y)), d = shape(p, h, k), u = z.y;

    float sh = 0;
    if (s.z > 0) {
        float x = saturate(1 - max(cast(p - float2(0, s.w * .22), h, k), 0) / (s.w * .78));
        sh = s.z * x * x * x;
    }
    float cov = saturate(.5 - d);
    // Windows cuts a window's corners itself, cut twice they'd be thin
    bool even = e.w > .5 && e.w < 2.5, wide = e.w > 2.5;
    if (even && e.w > 1.5) cov = 1;
    if (cov <= 0) return float4(0, 0, 0, sh * m.z);

    float n = hash(sp.xy) - .5, a = 1;
    float3 o1;
    float2 v = float2(.5, 0);
    float2 nr = float2(shape(p + v.xy, h, k) - shape(p - v.xy, h, k), shape(p + v.yx, h, k) - shape(p - v.yx, h, k));
    nr = nr / max(length(nr), 1e-4);
    float w = saturate(1 + d / max(g.y, 1));
    bool lens = m.y > 1.5;

    if (m.w > .5) {
        if (lens) {
            // a round rim: the closer to the edge, the further inwards the picture comes from
            float bend = 1 - sqrt(saturate(1 - w * w));
            float2 j = float2(n, hash(sp.yx + 17.3) - .5) * l.z * 26 * u;
            float2 off = -nr * bend * g.x * 2.2 + j;
            o1 = float3(look(sp.xy + off * (1 - g.z * .5)).r, look(sp.xy + off).g, look(sp.xy + off * (1 + g.z * .5)).b);
        } else o1 = look(sp.xy);
        float y = dot(o1, float3(.2126, .7152, .0722));
        o1 = saturate(lerp(y.xxx, o1, s.x) * s.y);
        if (lens) o1 *= lerp(1, c.rgb / max(max(c.r, max(c.g, c.b)), .05), l.w);
        o1 = lerp(o1, c.rgb, c.a);
    } else {
        // the system's live blur shows through from behind the window
        a = lens ? saturate(c.a + l.w * .3) : c.a;
        o1 = c.rgb;
    }

    float hl = 0;
    if (lens) {
        o1 = lerp(o1, 1, l.z * .08);
        // a window's corners would fall out of the line with the light from one side
        float f = even ? 0 : dot(nr, l.xy);
        // long straight edges would be white from end to end, so on a window it fades along them
        if (wide) f = dot(normalize(p / h + 1e-4), l.xy);
        float rim = smoothstep(-2.4 * u, -.7 * u, d);
        hl = rim * g.w * (.12 + .8 * pow(even ? .7 : abs(f), 3)) + pow(w, 4) * g.w * (.03 + .16 * saturate(f));
        if (o.w > .5) {
            // something small: just a soft shine at two corners across from each other, fading along the edges
            float2 q = p / h;
            hl = smoothstep(-1.9 * u, -.5 * u, d) * g.w * (.07 + .42 * pow(abs(q.x + q.y) * .5, 3));
        } else o1 *= 1 - pow(w, 3) * .14 * saturate(-f);
    } else {
        if (m.y > .5) o1 += n * .03;
    }
    float edge = smoothstep(-(z.z + .4) * u, -(z.z - .4) * u, d) * z.x;
    if (z.w < .5) hl += edge * (dot(c.rgb, float3(.3, .59, .11)) < .55 ? .28 : -.22);
    o1 += n / 255;
    float3 q = saturate(o1) * a;
    q = hl >= 0 ? q + (1 - q) * saturate(hl) : q * (1 + hl);
    a = saturate(a + abs(hl) * (1 - a));
    if (z.w > .5) {
        q = lerp(q, o.rgb, edge);
        a = lerp(a, 1, edge);
    }
    return float4(q * cov, a * cov + sh * (1 - cov)) * m.z;
}
