// White noise. Every function advances `state`.

fn next_u32(state: ptr<function, u32>) -> u32 {
    *state = *state * 747796405u + 2891336453u;
    let word = ((*state >> ((*state >> 28u) + 4u)) ^ *state) * 277803737u;
    return (word >> 22u) ^ word;
}

fn random_1(state: ptr<function, u32>) -> f32 {
    return f32(next_u32(state) >> 8u) * (1.0 / 16777216.0);
}

fn random_2(state: ptr<function, u32>) -> vec2<f32> {
    let x = random_1(state);
    return vec2(x, random_1(state));
}

fn random_3(state: ptr<function, u32>) -> vec3<f32> {
    let xy = random_2(state);
    return vec3(xy, random_1(state));
}

fn hash(value: u32) -> u32 {
    var state = value;
    return next_u32(&state);
}
