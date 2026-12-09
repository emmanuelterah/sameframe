// Fixed-shape workgroup reduction. The tree depends only on WORKGROUP,
// never on scheduling: no atomics, explicit barriers between levels.
// CPU oracle: reference::workgroup_tree_sum.

const WORKGROUP: u32 = 256u;

@group(0) @binding(0) var<storage, read> input: array<f32>;
@group(0) @binding(1) var<storage, read_write> output: array<f32>;
@group(0) @binding(2) var<uniform> n: u32;

var<workgroup> scratch: array<f32, WORKGROUP>;

@compute @workgroup_size(256)
fn reduce_block(
    @builtin(local_invocation_index) lid: u32,
    @builtin(workgroup_id) wid: vec3<u32>,
) {
    let gid = wid.x * WORKGROUP + lid;
    scratch[lid] = select(0.0, input[gid], gid < n);
    workgroupBarrier();

    var stride = WORKGROUP / 2u;
    loop {
        if (stride == 0u) { break; }
        if (lid < stride) {
            scratch[lid] = scratch[lid] + scratch[lid + stride];
        }
        workgroupBarrier();
        stride = stride / 2u;
    }
    if (lid == 0u) {
        output[wid.x] = scratch[0];
    }
}
