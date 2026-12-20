// Small 3D voxel models for decorative blocks (instead of flat 2D sprites).
// Coordinates are in texture pixels (0..16) inside the block.
use crate::blocks::*;

pub struct MBox {
    pub min: [f32; 3],
    pub max: [f32; 3],
    /// pixel rect (u0, v0, u1, v1) of the tile used on every face; None = projected
    pub uv: Option<[f32; 4]>,
    pub tile: u8,
    pub emissive: bool,
}

fn b(min: [f32; 3], max: [f32; 3], uv: Option<[f32; 4]>, tile: u8, emissive: bool) -> MBox {
    MBox { min, max, uv, tile, emissive }
}

pub fn model(id: BlockId) -> Vec<MBox> {
    let d = def(id);
    let tl = d.tex[1];
    if is_door(id) {
        let (f, open, _) = door_info(id);
        return vec![door_box(f, if open { 1.0 } else { 0.0 })];
    }
    if is_roof(id) {
        return roof_boxes(id);
    }
    if id == CHEST {
        let side = crate::blocks::t::WCHEST_SIDE;
        let top = crate::blocks::t::WCHEST_TOP;
        return vec![
            b([1.0, 0.0, 1.0], [15.0, 10.0, 15.0], None, side, false),
            b([0.6, 10.0, 0.6], [15.4, 14.0, 15.4], None, top, false), // lid
            b([7.0, 7.0, 0.2], [9.0, 11.0, 0.6], None, crate::blocks::t::GILDED, false), // latch
        ];
    }
    if is_stairs(id) {
        let f = (id - STAIRS0) % 4;
        let tile = def(id).tex[1];
        let (a0, a1) = rot_box([0.0, 8.0, 8.0], [16.0, 16.0, 16.0], f);
        return vec![b([0.0, 0.0, 0.0], [16.0, 8.0, 16.0], None, tile, false), b(a0, a1, None, tile, false)];
    }
    if is_slab(id) {
        return vec![b([0.0, 0.0, 0.0], [16.0, 8.0, 16.0], None, def(id).tex[1], false)];
    }
    if is_wall(id) {
        let along_x = (id - WALL0) % 2 == 0;
        let tile = def(id).tex[1];
        return if along_x {
            vec![b([0.0, 0.0, 4.0], [16.0, 13.0, 12.0], None, tile, false), b([4.0, 13.0, 4.0], [12.0, 16.0, 12.0], None, tile, false)]
        } else {
            vec![b([4.0, 0.0, 0.0], [12.0, 13.0, 16.0], None, tile, false), b([4.0, 13.0, 4.0], [12.0, 16.0, 12.0], None, tile, false)]
        };
    }
    if id == GRAVE {
        let t = def(id).tex[1];
        return vec![
            b([2.0, 0.0, 3.0], [14.0, 2.0, 13.0], None, t, false),
            b([4.0, 2.0, 6.5], [12.0, 12.0, 9.5], None, t, false),
            b([5.0, 12.0, 6.5], [11.0, 13.5, 9.5], None, t, false),
            b([7.25, 6.0, 6.0], [8.75, 11.0, 6.5], None, crate::blocks::t::OBSIDIAN, false), // carved cross
            b([5.75, 8.5, 6.0], [10.25, 9.5, 6.5], None, crate::blocks::t::OBSIDIAN, false),
        ];
    }
    if id == CHIMNEY || id == CHIMNEY_TOP {
        return chimney_boxes(id == CHIMNEY_TOP);
    }
    match id {
        TORCH | WALL_TORCH..=WALL_TORCH_LAST => vec![
            b([7.0, 0.0, 7.0], [9.0, 10.0, 9.0], Some([7.0, 6.0, 9.0, 16.0]), tl, false),
            b([6.5, 10.0, 6.5], [9.5, 12.5, 9.5], Some([6.0, 3.0, 10.0, 6.0]), tl, true),
            b([7.25, 12.5, 7.25], [8.75, 14.0, 8.75], Some([7.0, 2.0, 9.0, 3.5]), tl, true),
        ],
        FLOWER_RED | FLOWER_YELLOW => vec![
            b([7.5, 0.0, 7.5], [8.5, 10.0, 8.5], Some([7.0, 8.0, 8.0, 16.0]), tl, false),
            b([5.0, 3.0, 7.5], [7.5, 4.0, 8.5], Some([7.0, 9.0, 8.0, 12.0]), tl, false),
            b([8.5, 5.0, 7.5], [11.0, 6.0, 8.5], Some([7.0, 9.0, 8.0, 12.0]), tl, false),
            b([6.0, 10.0, 6.0], [10.0, 12.5, 10.0], Some([5.0, 3.0, 10.0, 7.5]), tl, false),
            b([7.0, 12.5, 7.0], [9.0, 13.5, 9.0], Some([7.0, 4.5, 8.0, 5.5]), tl, false),
        ],
        GLOW_SHROOM => vec![
            b([7.0, 0.0, 7.0], [9.0, 6.0, 9.0], Some([5.0, 9.0, 6.0, 15.0]), tl, false),
            b([4.0, 6.0, 4.0], [12.0, 8.5, 12.0], Some([2.0, 6.0, 9.0, 8.0]), tl, true),
            b([5.5, 8.5, 5.5], [10.5, 9.5, 10.5], Some([3.0, 5.0, 8.0, 6.0]), tl, true),
            b([11.5, 0.0, 3.5], [12.5, 3.0, 4.5], Some([11.0, 11.0, 12.0, 15.0]), tl, false),
            b([10.0, 3.0, 2.0], [14.0, 4.5, 6.0], Some([9.0, 8.0, 14.0, 10.0]), tl, true),
        ],
        STALAGMITE => vec![
            b([4.0, 0.0, 4.0], [12.0, 5.0, 12.0], Some([4.0, 11.0, 12.0, 16.0]), tl, false),
            b([5.5, 5.0, 5.5], [10.5, 10.0, 10.5], Some([5.0, 6.0, 11.0, 11.0]), tl, false),
            b([6.8, 10.0, 6.8], [9.2, 14.0, 9.2], Some([6.0, 2.0, 10.0, 6.0]), tl, false),
            b([7.5, 14.0, 7.5], [8.5, 16.0, 8.5], Some([7.0, 0.0, 9.0, 2.0]), tl, false),
        ],
        STALACTITE => vec![
            b([4.0, 11.0, 4.0], [12.0, 16.0, 12.0], Some([4.0, 0.0, 12.0, 5.0]), tl, false),
            b([5.5, 6.0, 5.5], [10.5, 11.0, 10.5], Some([5.0, 5.0, 11.0, 10.0]), tl, false),
            b([6.8, 2.0, 6.8], [9.2, 6.0, 9.2], Some([6.0, 10.0, 10.0, 14.0]), tl, false),
            b([7.5, 0.0, 7.5], [8.5, 2.0, 8.5], Some([7.0, 14.0, 9.0, 16.0]), tl, false),
        ],
        CRYSTAL_SHARD => vec![
            b([6.0, 0.0, 6.5], [9.5, 13.0, 9.5], Some([0.0, 0.0, 6.0, 16.0]), t::CRYSTAL, true),
            b([6.8, 13.0, 7.2], [8.7, 15.0, 8.8], Some([2.0, 0.0, 5.0, 3.0]), t::CRYSTAL, true),
            b([2.5, 0.0, 3.0], [5.0, 8.0, 5.5], Some([6.0, 4.0, 10.0, 16.0]), t::CRYSTAL, true),
            b([10.5, 0.0, 10.0], [13.0, 9.5, 12.5], Some([10.0, 2.0, 14.0, 16.0]), t::CRYSTAL, true),
            b([11.0, 0.0, 3.0], [12.5, 5.0, 4.5], Some([4.0, 8.0, 7.0, 16.0]), t::CRYSTAL, true),
        ],
        ANCIENT_URN => vec![
            b([5.0, 0.0, 5.0], [11.0, 1.0, 11.0], Some([3.0, 13.0, 13.0, 15.0]), tl, false),
            b([3.5, 1.0, 3.5], [12.5, 8.0, 12.5], Some([0.0, 4.0, 16.0, 12.0]), tl, false),
            b([4.5, 8.0, 4.5], [11.5, 10.0, 11.5], Some([0.0, 1.0, 16.0, 3.0]), tl, false),
            b([6.0, 10.0, 6.0], [10.0, 13.0, 10.0], Some([4.0, 4.0, 12.0, 8.0]), tl, false),
            b([5.0, 13.0, 5.0], [11.0, 14.5, 11.0], Some([0.0, 1.0, 16.0, 3.0]), tl, false),
        ],
        BED_HEAD => vec![
            b([0.0, 0.0, 0.5], [16.0, 4.0, 15.5], None, t::DARK_PLANKS, false),
            b([0.0, 4.0, 1.0], [16.0, 7.0, 15.0], None, t::SHEET, false),
            b([1.5, 7.0, 2.5], [6.5, 9.5, 13.5], None, t::SHEET, false),
            b([6.5, 7.0, 1.0], [16.0, 8.0, 15.0], None, t::WOOL, false),
            b([0.0, 4.0, 0.0], [1.5, 13.0, 16.0], None, t::DARK_PLANKS, false),
        ],
        BED_FOOT => vec![
            b([0.0, 0.0, 0.5], [16.0, 4.0, 15.5], None, t::DARK_PLANKS, false),
            b([0.0, 4.0, 1.0], [16.0, 7.0, 15.0], None, t::SHEET, false),
            b([0.0, 7.0, 1.0], [15.0, 8.0, 15.0], None, t::WOOL, false),
            b([0.0, 3.0, 0.4], [15.0, 8.0, 1.0], None, t::WOOL, false),
            b([0.0, 3.0, 15.0], [15.0, 8.0, 15.6], None, t::WOOL, false),
            b([14.5, 4.0, 0.0], [16.0, 10.0, 16.0], None, t::DARK_PLANKS, false),
        ],
        TABLE => vec![
            b([0.0, 13.0, 0.0], [16.0, 16.0, 16.0], None, t::PLANKS, false),
            b([1.0, 0.0, 1.0], [3.5, 13.0, 3.5], None, t::DARK_PLANKS, false),
            b([12.5, 0.0, 1.0], [15.0, 13.0, 3.5], None, t::DARK_PLANKS, false),
            b([1.0, 0.0, 12.5], [3.5, 13.0, 15.0], None, t::DARK_PLANKS, false),
            b([12.5, 0.0, 12.5], [15.0, 13.0, 15.0], None, t::DARK_PLANKS, false),
        ],
        CHAIR => vec![
            b([3.0, 7.0, 3.0], [13.0, 9.0, 13.0], None, t::PLANKS, false),
            b([3.5, 0.0, 3.5], [5.0, 7.0, 5.0], None, t::DARK_PLANKS, false),
            b([11.0, 0.0, 3.5], [12.5, 7.0, 5.0], None, t::DARK_PLANKS, false),
            b([3.5, 0.0, 11.0], [5.0, 7.0, 12.5], None, t::DARK_PLANKS, false),
            b([11.0, 0.0, 11.0], [12.5, 7.0, 12.5], None, t::DARK_PLANKS, false),
            b([3.0, 9.0, 11.5], [13.0, 16.0, 13.0], None, t::DARK_PLANKS, false),
        ],
        FLOWER_POT => vec![
            b([5.0, 0.0, 5.0], [11.0, 6.0, 11.0], None, t::POT, false),
            b([6.5, 6.0, 6.5], [9.5, 10.0, 9.5], None, t::OAK_LEAVES, false),
            b([5.5, 9.0, 7.0], [10.5, 11.0, 9.0], None, t::OAK_LEAVES, false),
            b([6.5, 10.5, 6.5], [9.5, 13.0, 9.5], Some([5.0, 3.0, 10.0, 7.5]), t::FLOWER_RED, false),
        ],
        FENCE => vec![
            b([6.0, 0.0, 6.0], [10.0, 16.0, 10.0], None, t::DARK_PLANKS, false),
            b([0.0, 6.0, 7.0], [16.0, 8.5, 9.0], None, t::DARK_PLANKS, false),
            b([0.0, 11.0, 7.0], [16.0, 13.5, 9.0], None, t::DARK_PLANKS, false),
            b([7.0, 6.0, 0.0], [9.0, 8.5, 16.0], None, t::DARK_PLANKS, false),
            b([7.0, 11.0, 0.0], [9.0, 13.5, 16.0], None, t::DARK_PLANKS, false),
        ],
        LILY_PAD => vec![b([0.0, 0.0, 0.0], [16.0, 0.4, 16.0], None, t::LILY, false)],
        LOTUS => {
            let p = Some([0.0, 0.0, 8.0, 8.0]);
            vec![
                b([0.0, 0.0, 0.0], [16.0, 0.4, 16.0], None, t::LILY, false),
                b([4.5, 0.4, 6.0], [11.5, 2.5, 10.0], p, t::DECOR, false),
                b([6.0, 0.4, 4.5], [10.0, 2.5, 11.5], p, t::DECOR, false),
                b([5.5, 2.5, 6.5], [10.5, 4.5, 9.5], p, t::DECOR, false),
                b([6.5, 2.5, 5.5], [9.5, 4.5, 10.5], p, t::DECOR, false),
                b([7.0, 4.5, 7.0], [9.0, 5.5, 9.0], Some([8.0, 8.0, 10.0, 10.0]), t::PETAL_YELLOW, false),
            ]
        }
        SHELL => {
            let p = Some([8.0, 0.0, 16.0, 8.0]);
            vec![b([5.0, 0.0, 6.0], [11.0, 1.5, 10.5], p, t::DECOR, false), b([6.0, 1.5, 7.0], [10.0, 2.6, 9.5], p, t::DECOR, false), b([3.0, 0.0, 3.0], [5.0, 1.0, 4.5], p, t::DECOR, false)]
        }
        CATTAIL => {
            let stem = Some([0.0, 8.0, 4.0, 16.0]);
            let head = Some([4.0, 8.0, 8.0, 16.0]);
            vec![
                b([7.5, 0.0, 7.5], [8.5, 16.0, 8.5], stem, t::DECOR, false),
                b([7.0, 9.0, 7.0], [9.0, 14.5, 9.0], head, t::DECOR, false),
                b([4.0, 0.0, 10.0], [4.8, 12.0, 10.8], stem, t::DECOR, false),
                b([3.6, 7.0, 9.6], [5.2, 11.0, 11.2], head, t::DECOR, false),
                b([10.5, 0.0, 4.0], [11.0, 10.0, 6.5], stem, t::DECOR, false),
                b([5.5, 0.0, 3.5], [8.0, 7.0, 4.0], stem, t::DECOR, false),
            ]
        }
        CLOVER => {
            let leaf = Some([8.0, 8.0, 16.0, 16.0]);
            vec![
                b([7.0, 0.0, 7.0], [9.0, 12.0, 9.0], Some([0.0, 8.0, 4.0, 16.0]), t::DECOR, false),
                b([0.5, 12.0, 0.5], [7.8, 13.2, 7.8], leaf, t::DECOR, false),
                b([8.2, 12.0, 0.5], [15.5, 13.2, 7.8], leaf, t::DECOR, false),
                b([0.5, 12.0, 8.2], [7.8, 13.2, 15.5], leaf, t::DECOR, false),
                b([8.2, 12.0, 8.2], [15.5, 13.2, 15.5], leaf, t::DECOR, false),
            ]
        }
        _ => vec![b([4.0, 0.0, 4.0], [12.0, 8.0, 12.0], None, tl, false)],
    }
}

/// Emits all faces of a model. `push(pos, uv, face, emissive)` is called per vertex
/// (4 per face, CCW from outside) followed by the index generation done by the caller.
/// Returns quads as ([pos;4], [uv;4], face, emissive).
/// how a wall torch leans: its foot against the wall, the top tipped away from it
pub const WALL_TORCH_TILT: f32 = 0.4;

/// a point of the upright torch model (block units) moved onto the wall
pub fn wall_torch_point(id: BlockId, p: [f32; 3]) -> [f32; 3] {
    let d = wall_torch_dir(id);
    let (s, c) = WALL_TORCH_TILT.sin_cos();
    let (x, y, z) = (p[0] - 0.5, p[1], p[2] - 0.5);
    // tilt away from the wall around the foot of the stick
    let (x, y, z) = if d[0] != 0 {
        let a = -(d[0] as f32);
        (x * c + y * s * a, -x * s * a + y * c, z)
    } else {
        let a = -(d[2] as f32);
        (x, y * c - z * s * a, y * s * a + z * c)
    };
    // the foot sits low against the wall
    [0.5 + x + d[0] as f32 * 0.4, y + 0.2, 0.5 + z + d[2] as f32 * 0.4]
}

pub fn quads(id: BlockId) -> Vec<([[f32; 3]; 4], [[f32; 2]; 4], usize, bool)> {
    if is_wall_torch(id) {
        return quads(TORCH).into_iter().map(|(pos, uv, f, em)| (pos.map(|p| wall_torch_point(id, p)), uv, f, em)).collect();
    }
    let mut out = Vec::new();
    for bx in model(id) {
        let (tu, tv) = crate::atlas::tile_uv(bx.tile);
        let px = 1.0 / (crate::atlas::ATLAS as f32);
        let mn = bx.min;
        let mx = bx.max;
        // 6 faces: +X -X +Y -Y +Z -Z ; corners listed CCW seen from outside
        let faces: [(usize, [[f32; 3]; 4]); 6] = [
            (0, [[mx[0], mn[1], mx[2]], [mx[0], mn[1], mn[2]], [mx[0], mx[1], mn[2]], [mx[0], mx[1], mx[2]]]),
            (1, [[mn[0], mn[1], mn[2]], [mn[0], mn[1], mx[2]], [mn[0], mx[1], mx[2]], [mn[0], mx[1], mn[2]]]),
            (2, [[mn[0], mx[1], mx[2]], [mx[0], mx[1], mx[2]], [mx[0], mx[1], mn[2]], [mn[0], mx[1], mn[2]]]),
            (3, [[mn[0], mn[1], mn[2]], [mx[0], mn[1], mn[2]], [mx[0], mn[1], mx[2]], [mn[0], mn[1], mx[2]]]),
            (4, [[mn[0], mn[1], mx[2]], [mx[0], mn[1], mx[2]], [mx[0], mx[1], mx[2]], [mn[0], mx[1], mx[2]]]),
            (5, [[mx[0], mn[1], mn[2]], [mn[0], mn[1], mn[2]], [mn[0], mx[1], mn[2]], [mx[0], mx[1], mn[2]]]),
        ];
        for (f, corners) in faces {
            let mut uvs = [[0f32; 2]; 4];
            for k in 0..4 {
                let c = corners[k];
                // texel coordinates for this corner
                let (u, v) = match bx.uv {
                    Some(r) => {
                        // map the face's own extents onto the rect
                        let (a, amin, amax, bb, bmin, bmax) = match f {
                            0 | 1 => (c[2], mn[2], mx[2], c[1], mn[1], mx[1]),
                            4 | 5 => (c[0], mn[0], mx[0], c[1], mn[1], mx[1]),
                            _ => (c[0], mn[0], mx[0], c[2], mn[2], mx[2]),
                        };
                        let fa = (a - amin) / (amax - amin).max(1e-3);
                        let fb = (bb - bmin) / (bmax - bmin).max(1e-3);
                        let v = if f == 2 || f == 3 { r[1] + fb * (r[3] - r[1]) } else { r[3] - fb * (r[3] - r[1]) };
                        (r[0] + fa * (r[2] - r[0]), v)
                    }
                    None => match f {
                        0 | 1 => (c[2], 16.0 - c[1]),
                        4 | 5 => (c[0], 16.0 - c[1]),
                        _ => (c[0], c[2]),
                    },
                };
                let u = u.clamp(0.05, 15.95);
                let v = v.clamp(0.05, 15.95);
                uvs[k] = [tu + u * px, tv + v * px];
            }
            let pos = corners.map(|c| [c[0] / 16.0, c[1] / 16.0, c[2] / 16.0]);
            out.push((pos, uvs, f, bx.emissive));
        }
    }
    out
}

/// selection / hit box of a block inside its cell (block units, 0..1)
pub fn bounds(id: BlockId) -> ([f32; 3], [f32; 3]) {
    if is_wall_torch(id) {
        let mut mn = [1.0f32; 3];
        let mut mx = [0.0f32; 3];
        for (pos, ..) in quads(id) {
            for p in pos {
                for i in 0..3 {
                    mn[i] = mn[i].min(p[i] - 0.03);
                    mx[i] = mx[i].max(p[i] + 0.03);
                }
            }
        }
        return (mn.map(|v| v.max(0.0)), mx.map(|v| v.min(1.0)));
    }
    match def(id).shape {
        crate::blocks::Shape::Model => {
            let mut mn = [16.0f32; 3];
            let mut mx = [0.0f32; 3];
            for b in model(id) {
                for i in 0..3 {
                    mn[i] = mn[i].min(b.min[i]);
                    mx[i] = mx[i].max(b.max[i]);
                }
            }
            if mn[0] > mx[0] {
                return ([0.0; 3], [1.0; 3]);
            }
            // never thinner than 2 px so tiny things stay clickable
            for i in 0..3 {
                if mx[i] - mn[i] < 2.0 {
                    let c = (mx[i] + mn[i]) * 0.5;
                    mn[i] = (c - 1.0).max(0.0);
                    mx[i] = (c + 1.0).min(16.0);
                }
            }
            ([mn[0] / 16.0, mn[1] / 16.0, mn[2] / 16.0], [mx[0] / 16.0, mx[1] / 16.0, mx[2] / 16.0])
        }
        crate::blocks::Shape::Cross => ([0.15, 0.0, 0.15], [0.85, 0.85, 0.85]),
        _ => ([0.0; 3], [1.0; 3]),
    }
}

/// the door leaf inside its cell (pixels), for a facing and how far it is open (0..1).
/// Only exact at 0 and 1 (used for hit boxes); the drawn door is animated separately.
pub fn door_box(facing: u8, open: f32) -> MBox {
    door_box_m(facing, open, false)
}

/// `mirrored`: the right-hand leaf of a double door (hinge on the local +X side)
pub fn door_box_m(facing: u8, open: f32, mirrored: bool) -> MBox {
    // closed: along X on the local -Z side; open: along Z on the hinge side
    let (mn, mx) = if open < 0.5 {
        ([0.0, 0.0, 0.0], [16.0, 16.0, 3.0])
    } else if mirrored {
        ([13.0, 0.0, 0.0], [16.0, 16.0, 16.0])
    } else {
        ([0.0, 0.0, 0.0], [3.0, 16.0, 16.0])
    };
    let rot = |x: f32, z: f32| -> (f32, f32) {
        // rotate about the cell centre by -facing * 90 degrees (glam RotY convention)
        let (dx, dz) = (x - 8.0, z - 8.0);
        let (rx, rz) = match facing & 3 {
            0 => (dx, dz),
            1 => (-dz, dx),
            2 => (-dx, -dz),
            _ => (dz, -dx),
        };
        (rx + 8.0, rz + 8.0)
    };
    let (ax, az) = rot(mn[0], mn[2]);
    let (bx, bz) = rot(mx[0], mx[2]);
    b([ax.min(bx), 0.0, az.min(bz)], [ax.max(bx), 16.0, az.max(bz)], None, crate::blocks::t::DOOR_LOW, false)
}

/// rotate a box (pixels) about the cell centre by -facing * 90 degrees (same as doors)
fn rot_box(mn: [f32; 3], mx: [f32; 3], facing: u8) -> ([f32; 3], [f32; 3]) {
    let rot = |x: f32, z: f32| -> (f32, f32) {
        let (dx, dz) = (x - 8.0, z - 8.0);
        let (rx, rz) = match facing & 3 {
            0 => (dx, dz),
            1 => (-dz, dx),
            2 => (-dx, -dz),
            _ => (dz, -dx),
        };
        (rx + 8.0, rz + 8.0)
    };
    let (ax, az) = rot(mn[0], mn[2]);
    let (bx, bz) = rot(mx[0], mx[2]);
    ([ax.min(bx), mn[1], az.min(bz)], [ax.max(bx), mx[1], az.max(bz)])
}

/// a roof made of overlapping rows of shingles. Slopes climb one block per block: four rows,
/// each one a little over the row below so every row casts a soft edge; ridges are the
/// two sides meeting under a cap
fn roof_boxes(id: BlockId) -> Vec<MBox> {
    let (mat, shape) = roof_info(id);
    let tile = def(id).tex[1];
    let mut v = Vec::new();
    let lip = if mat == 1 { 1.5 } else { 1.0 }; // thatch hangs over more
    if shape < 4 {
        for i in 0..4 {
            let fi = i as f32;
            let (mn, mx) = rot_box([0.0, fi * 4.0, fi * 4.0 - lip], [16.0, fi * 4.0 + 4.0, 16.0], shape);
            v.push(b(mn, mx, None, tile, false));
        }
    } else {
        let f = if shape == 4 { 0 } else { 1 };
        for i in 0..3 {
            let fi = i as f32;
            let (mn, mx) = rot_box([0.0, fi * 4.0, fi * 4.0 - lip], [16.0, fi * 4.0 + 4.0, 16.0 - fi * 4.0 + lip], f);
            v.push(b(mn, mx, None, tile, false));
        }
        // ridge cap
        let (mn, mx) = rot_box([0.0, 12.0, 4.5], [16.0, 14.5, 11.5], f);
        v.push(b(mn, mx, None, tile, false));
    }
    v
}

/// a stone chimney; the top block has a wider rim and a sooty opening
fn chimney_boxes(top: bool) -> Vec<MBox> {
    let t = crate::blocks::t::CHIMNEY;
    let soot = crate::blocks::t::OBSIDIAN;
    if !top {
        return vec![b([2.0, 0.0, 2.0], [14.0, 16.0, 14.0], None, t, false)];
    }
    vec![
        b([2.0, 0.0, 2.0], [14.0, 11.0, 14.0], None, t, false),
        // rim
        b([1.0, 11.0, 1.0], [15.0, 14.0, 3.5], None, t, false),
        b([1.0, 11.0, 12.5], [15.0, 14.0, 15.0], None, t, false),
        b([1.0, 11.0, 3.5], [3.5, 14.0, 12.5], None, t, false),
        b([12.5, 11.0, 3.5], [15.0, 14.0, 12.5], None, t, false),
        // the sooty flue inside
        b([3.5, 11.0, 3.5], [12.5, 12.0, 12.5], None, soot, false),
        // two little stone caps on the corners
        b([1.5, 14.0, 1.5], [4.5, 15.5, 4.5], None, t, false),
        b([11.5, 14.0, 11.5], [14.5, 15.5, 14.5], None, t, false),
    ]
}
