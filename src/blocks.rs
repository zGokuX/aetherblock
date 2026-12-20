// Block definitions for AetherBlock.

pub type BlockId = u8;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Shape {
    Air,
    Cube,
    Cross,  // plants: crossed quads
    Model,  // small 3D voxel model (torches, flowers, mushrooms...)
    Liquid, // water / lava
}

#[derive(Clone, Copy)]
pub struct BlockDef {
    pub name: &'static str,
    pub shape: Shape,
    /// texture tiles: top, side, bottom
    pub tex: [u8; 3],
    /// blocks movement
    pub solid: bool,
    /// fully hides neighbouring faces
    pub opaque: bool,
    /// emitted light level 0..15
    pub light: u8,
    /// extra light attenuation when light passes through (leaves, water)
    pub filter: u8,
    /// waving in the wind (leaves, plants)
    pub wave: bool,
    /// can the player place it
    pub placeable: bool,
}

const fn d(
    name: &'static str,
    shape: Shape,
    tex: [u8; 3],
    solid: bool,
    opaque: bool,
    light: u8,
    filter: u8,
    wave: bool,
) -> BlockDef {
    BlockDef { name, shape, tex, solid, opaque, light, filter, wave, placeable: true }
}

pub const AIR: BlockId = 0;
pub const GRASS: BlockId = 1;
pub const DIRT: BlockId = 2;
pub const STONE: BlockId = 3;
pub const SAND: BlockId = 4;
pub const WATER: BlockId = 5;
pub const OAK_LOG: BlockId = 6;
pub const OAK_LEAVES: BlockId = 7;
pub const SNOW_GRASS: BlockId = 8;
pub const SNOW: BlockId = 9;
pub const PLANKS: BlockId = 10;
pub const COBBLE: BlockId = 11;
pub const GLASS: BlockId = 12;
pub const COAL_ORE: BlockId = 13;
pub const IRON_ORE: BlockId = 14;
pub const GOLD_ORE: BlockId = 15;
pub const AETHER_ORE: BlockId = 16;
pub const BEDROCK: BlockId = 17;
pub const BIRCH_LOG: BlockId = 18;
pub const BIRCH_LEAVES: BlockId = 19;
pub const PINE_LEAVES: BlockId = 20;
pub const CACTUS: BlockId = 21;
pub const TALL_GRASS: BlockId = 22;
pub const FLOWER_RED: BlockId = 23;
pub const FLOWER_YELLOW: BlockId = 24;
pub const CRYSTAL_GRASS: BlockId = 25;
pub const CRYSTAL: BlockId = 26;
pub const LANTERN: BlockId = 27;
pub const BRICKS: BlockId = 28;
pub const SANDSTONE: BlockId = 29;
pub const ICE: BlockId = 30;
pub const GRAVEL: BlockId = 31;
pub const AETHER_LOG: BlockId = 32;
pub const AETHER_LEAVES: BlockId = 33;
pub const DEAD_BUSH: BlockId = 34;
pub const GLOW_SHROOM: BlockId = 35;
pub const MOSSY_STONE: BlockId = 36;
pub const PINE_LOG: BlockId = 37;
pub const TORCH: BlockId = 38;
pub const LAVA: BlockId = 39;
pub const STALACTITE: BlockId = 40;
pub const STALAGMITE: BlockId = 41;
pub const CAVE_MOSS: BlockId = 42;
pub const GLOW_VINES: BlockId = 43;
pub const CALCITE: BlockId = 44;
pub const CRYSTAL_SHARD: BlockId = 45;
pub const DEEPSLATE: BlockId = 46;
// flowing liquids: level 1..7 (water) and 1..3 (lava)
pub const WATER_FLOW: BlockId = 47; // 47..=53
pub const LAVA_FLOW: BlockId = 54; // 54..=56
pub const OBSIDIAN: BlockId = 57;
pub const DRIPSTONE: BlockId = 58;
pub const BASALT: BlockId = 59;
pub const MAGMA: BlockId = 60;
pub const AMETHYST: BlockId = 61;
pub const ANCIENT_BRICKS: BlockId = 62;
pub const MOSSY_BRICKS: BlockId = 63;
pub const ANCIENT_PILLAR: BlockId = 64;
pub const ANCIENT_URN: BlockId = 65;
pub const ANCIENT_CHEST: BlockId = 66;
pub const GILDED: BlockId = 67;
pub const ROOF_TILES: BlockId = 68;
pub const THATCH: BlockId = 69;
pub const PLASTER: BlockId = 70;
pub const DARK_PLANKS: BlockId = 71;
pub const BED_HEAD: BlockId = 72;
pub const BED_FOOT: BlockId = 73;
pub const TABLE: BlockId = 74;
pub const CHAIR: BlockId = 75;
pub const BARREL: BlockId = 76;
pub const BOOKSHELF: BlockId = 77;
pub const FLOWER_POT: BlockId = 78;
pub const FENCE: BlockId = 79;
pub const HAY: BlockId = 80;
pub const WHEAT: BlockId = 81;
pub const FARMLAND: BlockId = 82;
pub const PATH: BlockId = 83;
/// doors: DOOR + facing*4 + open*2 + top (facing 0..3 = slab on the -Z, +X, +Z, -X side)
pub const DOOR: BlockId = 84;
pub const DOOR_LAST: BlockId = 99;
/// sloped roofs: ROOF0 + material*6 + shape (shape 0..3 = slope going down towards
/// -Z, +X, +Z, -X; 4 = ridge along X, 5 = ridge along Z). Materials: clay tiles, thatch, slate
pub const ROOF0: BlockId = 100;
pub const ROOF_LAST: BlockId = 117;
pub const CHIMNEY: BlockId = 118;
pub const CHIMNEY_TOP: BlockId = 119;
// volcanic and dead lands
pub const ASH: BlockId = 120;
pub const SCORIA: BlockId = 121;
pub const CHARRED_LOG: BlockId = 122;
pub const DEAD_GRASS: BlockId = 123;
pub const DEAD_LOG: BlockId = 124;
pub const DEAD_LEAVES: BlockId = 125;
pub const WITHERED_GRASS: BlockId = 126;
pub const CRACKED_BRICKS: BlockId = 127;
/// a wooden chest that can hold items
pub const CHEST: BlockId = 128;
pub const SULFUR: BlockId = 129;
// farming
pub const FARMLAND_WET: BlockId = 130;
/// young wheat: WHEAT_0..WHEAT_2, then the ripe WHEAT block
pub const WHEAT_0: BlockId = 131;
pub const WHEAT_2: BlockId = 133;
/// carrots: CARROT_0..CARROT_2 growing, CARROTS ripe
pub const CARROT_0: BlockId = 134;
pub const CARROT_2: BlockId = 136;
pub const CARROTS: BlockId = 137;
/// a stone kiln to smelt ores and cook food (lit while burning)
pub const FURNACE: BlockId = 138;
pub const FURNACE_LIT: BlockId = 139;
pub const WOOL_BLOCK: BlockId = 140;
// building
pub const STONE_BRICKS: BlockId = 141;
/// painted planks: red, blue, green
pub const PAINTED0: BlockId = 142;
/// coloured wool: red, orange, yellow, green, blue, purple, black, pink
pub const WOOL0: BlockId = 145;
/// stairs: STAIRS0 + material*4 + facing (materials: cobblestone, stone bricks, planks, dark planks)
pub const STAIRS0: BlockId = 153;
pub const STAIRS_LAST: BlockId = 168;
/// bottom slabs, same materials
pub const SLAB0: BlockId = 169;
pub const SLAB_LAST: BlockId = 172;
/// walls: WALL0 + material*2 + axis (materials: cobblestone, stone bricks; axis 0 = along X)
pub const WALL0: BlockId = 173;
pub const WALL_LAST: BlockId = 176;
// the Aether
pub const PORTAL: BlockId = 177;
pub const SKYSTONE: BlockId = 178;
pub const CLOUD: BlockId = 179;
/// a gravestone keeping the things of someone who died here
pub const GRAVE: BlockId = 180;
pub const SKYGRASS: BlockId = 181;
pub const SKY_ORE: BlockId = 182;
// the underground oasis and spooky caves
pub const COBWEB: BlockId = 183;
pub const MOSS_PINK: BlockId = 184;
pub const MOSS_TEAL: BlockId = 185;
pub const GLOWCAP_STEM: BlockId = 186;
pub const GLOWCAP0: BlockId = 187; // magenta, cyan, amber caps
pub const BLOOM0: BlockId = 190; // violet, azure, gold glowing flowers
// Christmas event
/// fir needles hung with baubles (Christmas trees and Santa's Village)
pub const XMAS_LEAVES: BlockId = 193;
/// a wrapped present: open it like a chest
pub const GIFT: BlockId = 194;
// fire (see fire.rs)
/// flames: burn on whatever is next to them
pub const FIRE: BlockId = 195;
/// planks after a fire: black, cracked and fragile
pub const CHARRED_PLANKS: BlockId = 196;
/// what is left of leaves after a fire: bare black twigs
pub const SCORCHED_LEAVES: BlockId = 197;
/// a log in the middle of burning: turning black, glowing embers
pub const SMOLDER_LOG: BlockId = 198;
/// planks in the middle of burning
pub const SMOLDER_PLANKS: BlockId = 199;
// new biomes (v0.31)
pub const PALM_LOG: BlockId = 200;
pub const PALM_LEAVES: BlockId = 201;
pub const REDWOOD_LOG: BlockId = 202;
pub const WILLOW_LEAVES: BlockId = 203;
pub const PLUM_LEAVES: BlockId = 204;
/// autumn marsh ground: rust-orange grass
pub const RUST_GRASS: BlockId = 205;
/// plum grove floor: dry grass strewn with purple petals
pub const LEAF_LITTER: BlockId = 206;
/// hot spring rims: white sinter and coloured mineral crusts
pub const SINTER: BlockId = 207;
pub const MINERAL_YELLOW: BlockId = 208;
pub const MINERAL_ORANGE: BlockId = 209;
pub const MINERAL_RED: BlockId = 210;
/// glowing blue cap of the giant cave mushrooms
pub const BLUE_CAP: BlockId = 211;
/// giant flowers
pub const GIANT_STEM: BlockId = 212;
pub const PETAL_WHITE: BlockId = 213;
pub const PETAL_PINK: BlockId = 214;
pub const PETAL_YELLOW: BlockId = 215;
pub const LILY_PAD: BlockId = 216;
pub const LOTUS: BlockId = 217;
pub const SHELL: BlockId = 218;
pub const CATTAIL: BlockId = 219;
/// a giant clover leaf (flat, on a stem)
pub const CLOVER: BlockId = 220;
pub const MUD: BlockId = 221;
/// a torch fixed to a wall, leaning out: +0 wall on +X, +1 on -X, +2 on +Z, +3 on -Z
pub const WALL_TORCH: BlockId = 222;
pub const WALL_TORCH_LAST: BlockId = 225;
/// (block ids must stay below 256; items start at 1000)
pub const NUM_BLOCKS: usize = 226;

pub fn is_wall_torch(b: BlockId) -> bool {
    (WALL_TORCH..=WALL_TORCH_LAST).contains(&b)
}

/// where the wall of a wall torch is, from the torch's cell
pub fn wall_torch_dir(b: BlockId) -> [i32; 3] {
    [[1, 0, 0], [-1, 0, 0], [0, 0, 1], [0, 0, -1]][(b - WALL_TORCH) as usize % 4]
}

/// the wall torch that hangs on a wall in direction `d` (x or z)
pub fn wall_torch_for(d: [i32; 3]) -> BlockId {
    WALL_TORCH
        + match d {
            [1, _, _] => 0,
            [-1, _, _] => 1,
            [_, _, 1] => 2,
            _ => 3,
        }
}

pub fn is_stairs(b: BlockId) -> bool {
    (STAIRS0..=STAIRS_LAST).contains(&b)
}
pub fn is_slab(b: BlockId) -> bool {
    (SLAB0..=SLAB_LAST).contains(&b)
}
pub fn is_wall(b: BlockId) -> bool {
    (WALL0..=WALL_LAST).contains(&b)
}
/// the four building materials of stairs and slabs
pub const STAIR_MATS: [BlockId; 4] = [COBBLE, STONE_BRICKS, PLANKS, DARK_PLANKS];
/// blocks that turn to face the player when placed
pub fn rotated_variant(id: BlockId, facing: u8, across_x: bool) -> BlockId {
    if is_stairs(id) {
        STAIRS0 + (id - STAIRS0) / 4 * 4 + facing % 4
    } else if is_wall(id) {
        WALL0 + (id - WALL0) / 2 * 2 + if across_x { 0 } else { 1 }
    } else {
        id
    }
}
/// the item a rotated block gives back
pub fn base_variant(id: BlockId) -> BlockId {
    if is_stairs(id) {
        STAIRS0 + (id - STAIRS0) / 4 * 4
    } else if is_wall(id) {
        WALL0 + (id - WALL0) / 2 * 2
    } else {
        id
    }
}

/// planted crops (growing or ripe)
pub fn is_crop(b: BlockId) -> bool {
    (WHEAT_0..=CARROTS).contains(&b) || b == WHEAT
}
/// growth stage 0..3 (3 = ripe) and the ripe block of a crop
pub fn crop_stage(b: BlockId) -> Option<(u8, BlockId)> {
    match b {
        WHEAT_0..=WHEAT_2 => Some((b - WHEAT_0, WHEAT)),
        WHEAT => Some((3, WHEAT)),
        CARROT_0..=CARROT_2 => Some((b - CARROT_0, CARROTS)),
        CARROTS => Some((3, CARROTS)),
        _ => None,
    }
}
pub fn is_farmland(b: BlockId) -> bool {
    b == FARMLAND || b == FARMLAND_WET
}
pub fn is_furnace(b: BlockId) -> bool {
    b == FURNACE || b == FURNACE_LIT
}

/// blocks you can open to store or take items
pub fn is_container(b: BlockId) -> bool {
    b == CHEST || b == ANCIENT_CHEST || b == FURNACE || b == FURNACE_LIT || b == GRAVE || b == GIFT
}

pub fn is_roof(b: BlockId) -> bool {
    (ROOF0..=ROOF_LAST).contains(&b)
}
/// (material, shape)
pub fn roof_info(b: BlockId) -> (u8, u8) {
    let k = b - ROOF0;
    (k / 6, k % 6)
}
pub const fn roof_id(mat: u8, shape: u8) -> BlockId {
    ROOF0 + (mat % 3) * 6 + shape % 6
}
/// roofs and chimneys are building parts: they don't need support and don't fall
pub fn is_structure(b: BlockId) -> bool {
    is_roof(b) || b == CHIMNEY || b == CHIMNEY_TOP || is_stairs(b) || is_slab(b) || is_wall(b) || b == GRAVE
}

pub fn is_door(b: BlockId) -> bool {
    (DOOR..=DOOR_LAST).contains(&b)
}
/// (facing, open, top)
pub fn door_info(b: BlockId) -> (u8, bool, bool) {
    let k = b - DOOR;
    (k / 4, k & 2 != 0, k & 1 != 0)
}
/// world direction the closed leaf runs along, from its hinge (local +X)
pub fn door_along(facing: u8) -> (i32, i32) {
    match facing & 3 {
        0 => (1, 0),
        1 => (0, 1),
        2 => (-1, 0),
        _ => (0, -1),
    }
}
pub fn door_id(facing: u8, open: bool, top: bool) -> BlockId {
    DOOR + (facing & 3) * 4 + (open as u8) * 2 + top as u8
}

// texture tile indices (see atlas.rs)
pub mod t {
    pub const GRASS_TOP: u8 = 0;
    pub const GRASS_SIDE: u8 = 1;
    pub const DIRT: u8 = 2;
    pub const STONE: u8 = 3;
    pub const SAND: u8 = 4;
    pub const WATER: u8 = 5;
    pub const OAK_LOG: u8 = 6;
    pub const LOG_TOP: u8 = 7;
    pub const OAK_LEAVES: u8 = 8;
    pub const SNOW: u8 = 9;
    pub const SNOW_SIDE: u8 = 10;
    pub const PLANKS: u8 = 11;
    pub const COBBLE: u8 = 12;
    pub const GLASS: u8 = 13;
    pub const COAL_ORE: u8 = 14;
    pub const IRON_ORE: u8 = 15;
    pub const GOLD_ORE: u8 = 16;
    pub const AETHER_ORE: u8 = 17;
    pub const BEDROCK: u8 = 18;
    pub const BIRCH_LOG: u8 = 19;
    pub const BIRCH_LEAVES: u8 = 20;
    pub const PINE_LEAVES: u8 = 21;
    pub const CACTUS_SIDE: u8 = 22;
    pub const CACTUS_TOP: u8 = 23;
    pub const TALL_GRASS: u8 = 24;
    pub const FLOWER_RED: u8 = 25;
    pub const FLOWER_YELLOW: u8 = 26;
    pub const CRYSTAL_GRASS_TOP: u8 = 27;
    pub const CRYSTAL_GRASS_SIDE: u8 = 28;
    pub const CRYSTAL: u8 = 29;
    pub const LANTERN: u8 = 30;
    pub const BRICKS: u8 = 31;
    pub const SANDSTONE: u8 = 32;
    pub const SANDSTONE_TOP: u8 = 33;
    pub const ICE: u8 = 34;
    pub const GRAVEL: u8 = 35;
    pub const AETHER_LOG: u8 = 36;
    pub const AETHER_LOG_TOP: u8 = 37;
    pub const AETHER_LEAVES: u8 = 38;
    pub const DEAD_BUSH: u8 = 39;
    pub const GLOW_SHROOM: u8 = 40;
    pub const MOSSY_STONE: u8 = 41;
    pub const PINE_LOG: u8 = 42;
    pub const BIRCH_TOP: u8 = 43;
    pub const LANTERN_TOP: u8 = 44;
    pub const PARTICLE_SPARK: u8 = 45;
    pub const TORCH: u8 = 46;
    pub const LAVA: u8 = 47;
    pub const STALACTITE: u8 = 48;
    pub const STALAGMITE: u8 = 49;
    pub const MOSS: u8 = 50;
    pub const GLOW_VINES: u8 = 51;
    pub const CALCITE: u8 = 52;
    pub const CRYSTAL_SHARD: u8 = 53;
    pub const OAK_TUFT: u8 = 54;
    pub const BIRCH_TUFT: u8 = 55;
    pub const PINE_TUFT: u8 = 56;
    pub const AETHER_TUFT: u8 = 57;
    pub const DEEPSLATE: u8 = 58;
    pub const DEEPSLATE_TOP: u8 = 59;
    pub const OBSIDIAN: u8 = 60;
    pub const SKIN: u8 = 61;
    pub const SLEEVE: u8 = 62;
    pub const DRIPSTONE: u8 = 63;
    pub const BASALT: u8 = 64;
    pub const BASALT_TOP: u8 = 65;
    pub const MAGMA: u8 = 66;
    pub const AMETHYST: u8 = 67;
    pub const ANCIENT_BRICKS: u8 = 68;
    pub const MOSSY_BRICKS: u8 = 69;
    pub const PILLAR: u8 = 70;
    pub const PILLAR_TOP: u8 = 71;
    pub const URN: u8 = 72;
    pub const CHEST_SIDE: u8 = 73;
    pub const CHEST_TOP: u8 = 74;
    pub const GILDED: u8 = 75;
    pub const RAIN: u8 = 76;
    pub const FACE: u8 = 77;
    pub const HAIR: u8 = 78;
    pub const PANTS: u8 = 79;
    pub const ROOF: u8 = 80;
    pub const THATCH: u8 = 81;
    pub const PLASTER: u8 = 82;
    pub const DARK_PLANKS: u8 = 83;
    pub const WOOL: u8 = 84;
    pub const SHEET: u8 = 85;
    pub const BARREL_SIDE: u8 = 86;
    pub const BARREL_TOP: u8 = 87;
    pub const BOOKSHELF: u8 = 88;
    pub const POT: u8 = 89;
    pub const HAY_SIDE: u8 = 90;
    pub const HAY_TOP: u8 = 91;
    pub const WHEAT: u8 = 92;
    pub const FARMLAND: u8 = 93;
    pub const PATH_TOP: u8 = 94;
    /// 95..=112: item sprites (tools, ingots, food)
    pub const ITEM0: u8 = 95;
    pub const DOOR_LOW: u8 = 113;
    pub const DOOR_TOP: u8 = 114;
    pub const DOOR_ICON: u8 = 115;
    pub const SLATE: u8 = 116;
    pub const CHIMNEY: u8 = 117;
    pub const ASH: u8 = 118;
    pub const SCORIA: u8 = 119;
    pub const CHARRED: u8 = 120;
    pub const CHARRED_TOP: u8 = 121;
    pub const DEAD_GRASS_TOP: u8 = 122;
    pub const DEAD_GRASS_SIDE: u8 = 123;
    pub const DEAD_LOG: u8 = 124;
    pub const DEAD_LOG_TOP: u8 = 125;
    pub const DEAD_LEAVES: u8 = 126;
    pub const WITHERED: u8 = 127;
    pub const CRACKED_BRICKS: u8 = 128;
    pub const WCHEST_SIDE: u8 = 129;
    pub const WCHEST_TOP: u8 = 130;
    pub const SULFUR: u8 = 131;
    pub const FARMLAND_WET: u8 = 132;
    pub const WHEAT_S0: u8 = 133;
    pub const WHEAT_S1: u8 = 134;
    pub const WHEAT_S2: u8 = 135;
    pub const CARROT_S0: u8 = 136;
    pub const CARROT_S1: u8 = 137;
    pub const CARROT_S2: u8 = 138;
    pub const CARROT_S3: u8 = 139;
    pub const FURNACE_SIDE: u8 = 140;
    pub const FURNACE_LIT: u8 = 141;
    pub const FURNACE_TOP: u8 = 142;
    pub const WHITE_WOOL: u8 = 143;
    /// 144..189: more item sprites
    pub const ITEM1: u8 = 144;
    pub const STONE_BRICKS: u8 = 190;
    pub const PAINTED0: u8 = 191;
    pub const WOOL0: u8 = 194;
    pub const PORTAL: u8 = 202;
    pub const SKYSTONE: u8 = 203;
    pub const CLOUD: u8 = 204;
    pub const GRAVE: u8 = 205;
    pub const SKYGRASS_TOP: u8 = 206;
    pub const SKYGRASS_SIDE: u8 = 207;
    pub const SKY_ORE: u8 = 208;
    /// armour as worn on a character: leather, iron, zephyrite
    pub const ARMOR_TEX0: u8 = 209;
    pub const COBWEB: u8 = 212;
    pub const MOSS_PINK: u8 = 213;
    pub const MOSS_TEAL: u8 = 214;
    pub const STEM: u8 = 215;
    pub const STEM_TOP: u8 = 216;
    pub const CAP0: u8 = 217;
    pub const BLOOM0: u8 = 220;
    pub const XMAS_LEAVES: u8 = 223;
    pub const GIFT_SIDE: u8 = 224;
    pub const GIFT_TOP: u8 = 225;
    pub const SMOLDER_LOG: u8 = 227;
    pub const SMOLDER_LOG_TOP: u8 = 228;
    pub const SMOLDER_PLANKS: u8 = 229;
    pub const CHARRED_PLANKS: u8 = 230;
    pub const SCORCHED_LEAVES: u8 = 231;
    /// four frames of moving flames side by side (the shader steps through them)
    pub const FIRE: u8 = 232;
    pub const PALM_LOG: u8 = 236;
    pub const PALM_LEAVES: u8 = 237;
    pub const REDWOOD_LOG: u8 = 238;
    pub const REDWOOD_TOP: u8 = 239;
    pub const WILLOW_LEAVES: u8 = 240;
    pub const PLUM_LEAVES: u8 = 241;
    pub const RUST_TOP: u8 = 242;
    pub const RUST_SIDE: u8 = 243;
    pub const LEAF_LITTER: u8 = 244;
    pub const SINTER: u8 = 245;
    pub const MINERAL_YELLOW: u8 = 246;
    pub const MINERAL_ORANGE: u8 = 247;
    pub const MINERAL_RED: u8 = 248;
    pub const BLUE_CAP: u8 = 249;
    pub const GIANT_STEM: u8 = 250;
    pub const PETAL_WHITE: u8 = 251;
    pub const PETAL_PINK: u8 = 252;
    pub const PETAL_YELLOW: u8 = 253;
    /// a round floating leaf with a notch (cut out)
    pub const LILY: u8 = 254;
    /// little sprites for models: lotus petals, shell, cattail, clover leaf
    pub const DECOR: u8 = 255;
    /// (the old unused flame tile)
    pub const MUD: u8 = 226;
    pub const NUM_TILES: usize = 256;
}

use Shape::*;

pub static BLOCKS: [BlockDef; NUM_BLOCKS] = [
    BlockDef { name: "Air", shape: Air, tex: [0, 0, 0], solid: false, opaque: false, light: 0, filter: 0, wave: false, placeable: false },
    d("Grass", Cube, [t::GRASS_TOP, t::GRASS_SIDE, t::DIRT], true, true, 0, 0, false),
    d("Dirt", Cube, [t::DIRT; 3], true, true, 0, 0, false),
    d("Stone", Cube, [t::STONE; 3], true, true, 0, 0, false),
    d("Sand", Cube, [t::SAND; 3], true, true, 0, 0, false),
    BlockDef { name: "Water", shape: Liquid, tex: [t::WATER; 3], solid: false, opaque: false, light: 0, filter: 2, wave: false, placeable: true },
    d("Oak Log", Cube, [t::LOG_TOP, t::OAK_LOG, t::LOG_TOP], true, true, 0, 0, false),
    d("Oak Leaves", Cube, [t::OAK_LEAVES; 3], true, false, 0, 1, true),
    d("Snowy Grass", Cube, [t::SNOW, t::SNOW_SIDE, t::DIRT], true, true, 0, 0, false),
    d("Snow", Cube, [t::SNOW; 3], true, true, 0, 0, false),
    d("Planks", Cube, [t::PLANKS; 3], true, true, 0, 0, false),
    d("Cobblestone", Cube, [t::COBBLE; 3], true, true, 0, 0, false),
    d("Glass", Cube, [t::GLASS; 3], true, false, 0, 0, false),
    d("Coal Ore", Cube, [t::COAL_ORE; 3], true, true, 0, 0, false),
    d("Iron Ore", Cube, [t::IRON_ORE; 3], true, true, 0, 0, false),
    d("Gold Ore", Cube, [t::GOLD_ORE; 3], true, true, 0, 0, false),
    d("Aether Ore", Cube, [t::AETHER_ORE; 3], true, true, 7, 0, false),
    d("Bedrock", Cube, [t::BEDROCK; 3], true, true, 0, 0, false),
    d("Birch Log", Cube, [t::BIRCH_TOP, t::BIRCH_LOG, t::BIRCH_TOP], true, true, 0, 0, false),
    d("Birch Leaves", Cube, [t::BIRCH_LEAVES; 3], true, false, 0, 1, true),
    d("Pine Needles", Cube, [t::PINE_LEAVES; 3], true, false, 0, 1, true),
    d("Cactus", Cube, [t::CACTUS_TOP, t::CACTUS_SIDE, t::CACTUS_TOP], true, true, 0, 0, false),
    d("Tall Grass", Cross, [t::TALL_GRASS; 3], false, false, 0, 0, true),
    d("Ember Bloom", Model, [t::FLOWER_RED; 3], false, false, 0, 0, true),
    d("Sun Petal", Model, [t::FLOWER_YELLOW; 3], false, false, 0, 0, true),
    d("Crystal Moss", Cube, [t::CRYSTAL_GRASS_TOP, t::CRYSTAL_GRASS_SIDE, t::DIRT], true, true, 0, 0, false),
    d("Aether Crystal", Cube, [t::CRYSTAL; 3], true, false, 12, 0, false),
    d("Lantern Block", Cube, [t::LANTERN_TOP, t::LANTERN, t::LANTERN_TOP], true, true, 15, 0, false),
    d("Bricks", Cube, [t::BRICKS; 3], true, true, 0, 0, false),
    d("Sandstone", Cube, [t::SANDSTONE_TOP, t::SANDSTONE, t::SANDSTONE_TOP], true, true, 0, 0, false),
    d("Ice", Cube, [t::ICE; 3], true, false, 0, 1, false),
    d("Gravel", Cube, [t::GRAVEL; 3], true, true, 0, 0, false),
    d("Aetherwood Log", Cube, [t::AETHER_LOG_TOP, t::AETHER_LOG, t::AETHER_LOG_TOP], true, true, 0, 0, false),
    d("Aetherwood Leaves", Cube, [t::AETHER_LEAVES; 3], true, false, 0, 1, true),
    d("Dry Shrub", Cross, [t::DEAD_BUSH; 3], false, false, 0, 0, true),
    d("Glowshroom", Model, [t::GLOW_SHROOM; 3], false, false, 7, 0, false),
    d("Mossy Stone", Cube, [t::MOSSY_STONE; 3], true, true, 0, 0, false),
    d("Pine Log", Cube, [t::LOG_TOP, t::PINE_LOG, t::LOG_TOP], true, true, 0, 0, false),
    d("Torch", Model, [t::TORCH; 3], false, false, 14, 0, false),
    BlockDef { name: "Lava", shape: Liquid, tex: [t::LAVA; 3], solid: false, opaque: false, light: 15, filter: 3, wave: false, placeable: true },
    d("Stalactite", Model, [t::STALACTITE; 3], false, false, 0, 0, false),
    d("Stalagmite", Model, [t::STALAGMITE; 3], false, false, 0, 0, false),
    d("Cave Moss", Cube, [t::MOSS, t::MOSS, t::MOSS], true, true, 0, 0, false),
    d("Glow Vines", Cross, [t::GLOW_VINES; 3], false, false, 6, 0, true),
    d("Calcite", Cube, [t::CALCITE; 3], true, true, 0, 0, false),
    d("Crystal Shard", Model, [t::CRYSTAL_SHARD; 3], false, false, 9, 0, false),
    d("Deepslate", Cube, [t::DEEPSLATE_TOP, t::DEEPSLATE, t::DEEPSLATE_TOP], true, true, 0, 0, false),
    flow_w("Flowing Water"), flow_w("Flowing Water"), flow_w("Flowing Water"), flow_w("Flowing Water"),
    flow_w("Flowing Water"), flow_w("Flowing Water"), flow_w("Flowing Water"),
    flow_l(), flow_l(), flow_l(),
    d("Obsidian", Cube, [t::OBSIDIAN; 3], true, true, 0, 0, false),
    d("Dripstone", Cube, [t::DRIPSTONE; 3], true, true, 0, 0, false),
    d("Basalt", Cube, [t::BASALT_TOP, t::BASALT, t::BASALT_TOP], true, true, 0, 0, false),
    d("Magma", Cube, [t::MAGMA; 3], true, true, 9, 0, false),
    d("Amethyst", Cube, [t::AMETHYST; 3], true, true, 5, 0, false),
    d("Ancient Bricks", Cube, [t::ANCIENT_BRICKS; 3], true, true, 0, 0, false),
    d("Mossy Ancient Bricks", Cube, [t::MOSSY_BRICKS; 3], true, true, 0, 0, false),
    d("Ancient Pillar", Cube, [t::PILLAR_TOP, t::PILLAR, t::PILLAR_TOP], true, true, 0, 0, false),
    d("Ancient Urn", Model, [t::URN; 3], false, false, 0, 0, false),
    d("Ancient Chest", Cube, [t::CHEST_TOP, t::CHEST_SIDE, t::CHEST_TOP], true, true, 0, 0, false),
    d("Gilded Block", Cube, [t::GILDED; 3], true, true, 0, 0, false),
    d("Roof Tiles", Cube, [t::ROOF; 3], true, true, 0, 0, false),
    d("Thatch", Cube, [t::THATCH; 3], true, true, 0, 0, false),
    d("Plaster", Cube, [t::PLASTER; 3], true, true, 0, 0, false),
    d("Dark Planks", Cube, [t::DARK_PLANKS; 3], true, true, 0, 0, false),
    d("Bed (Head)", Model, [t::SHEET; 3], false, false, 0, 0, false),
    d("Bed (Foot)", Model, [t::WOOL; 3], false, false, 0, 0, false),
    d("Table", Model, [t::PLANKS; 3], true, false, 0, 0, false),
    d("Chair", Model, [t::PLANKS; 3], false, false, 0, 0, false),
    d("Barrel", Cube, [t::BARREL_TOP, t::BARREL_SIDE, t::BARREL_TOP], true, true, 0, 0, false),
    d("Bookshelf", Cube, [t::PLANKS, t::BOOKSHELF, t::PLANKS], true, true, 0, 0, false),
    d("Flower Pot", Model, [t::POT; 3], false, false, 0, 0, false),
    d("Fence", Model, [t::DARK_PLANKS; 3], true, false, 0, 0, false),
    d("Hay Bale", Cube, [t::HAY_TOP, t::HAY_SIDE, t::HAY_TOP], true, true, 0, 0, false),
    d("Wheat", Cross, [t::WHEAT; 3], false, false, 0, 0, true),
    d("Farmland", Cube, [t::FARMLAND, t::DIRT, t::DIRT], true, true, 0, 0, false),
    d("Dirt Path", Cube, [t::PATH_TOP, t::DIRT, t::DIRT], true, true, 0, 0, false),
    BlockDef { name: "Wooden Door", shape: Model, tex: [t::DOOR_TOP, t::DOOR_ICON, t::DOOR_LOW], solid: true, opaque: false, light: 0, filter: 0, wave: false, placeable: true },
    BlockDef { name: "Wooden Door", shape: Model, tex: [t::DOOR_TOP, t::DOOR_ICON, t::DOOR_LOW], solid: true, opaque: false, light: 0, filter: 0, wave: false, placeable: false },
    BlockDef { name: "Wooden Door", shape: Model, tex: [t::DOOR_TOP, t::DOOR_ICON, t::DOOR_LOW], solid: false, opaque: false, light: 0, filter: 0, wave: false, placeable: false },
    BlockDef { name: "Wooden Door", shape: Model, tex: [t::DOOR_TOP, t::DOOR_ICON, t::DOOR_LOW], solid: false, opaque: false, light: 0, filter: 0, wave: false, placeable: false },
    BlockDef { name: "Wooden Door", shape: Model, tex: [t::DOOR_TOP, t::DOOR_ICON, t::DOOR_LOW], solid: true, opaque: false, light: 0, filter: 0, wave: false, placeable: false },
    BlockDef { name: "Wooden Door", shape: Model, tex: [t::DOOR_TOP, t::DOOR_ICON, t::DOOR_LOW], solid: true, opaque: false, light: 0, filter: 0, wave: false, placeable: false },
    BlockDef { name: "Wooden Door", shape: Model, tex: [t::DOOR_TOP, t::DOOR_ICON, t::DOOR_LOW], solid: false, opaque: false, light: 0, filter: 0, wave: false, placeable: false },
    BlockDef { name: "Wooden Door", shape: Model, tex: [t::DOOR_TOP, t::DOOR_ICON, t::DOOR_LOW], solid: false, opaque: false, light: 0, filter: 0, wave: false, placeable: false },
    BlockDef { name: "Wooden Door", shape: Model, tex: [t::DOOR_TOP, t::DOOR_ICON, t::DOOR_LOW], solid: true, opaque: false, light: 0, filter: 0, wave: false, placeable: false },
    BlockDef { name: "Wooden Door", shape: Model, tex: [t::DOOR_TOP, t::DOOR_ICON, t::DOOR_LOW], solid: true, opaque: false, light: 0, filter: 0, wave: false, placeable: false },
    BlockDef { name: "Wooden Door", shape: Model, tex: [t::DOOR_TOP, t::DOOR_ICON, t::DOOR_LOW], solid: false, opaque: false, light: 0, filter: 0, wave: false, placeable: false },
    BlockDef { name: "Wooden Door", shape: Model, tex: [t::DOOR_TOP, t::DOOR_ICON, t::DOOR_LOW], solid: false, opaque: false, light: 0, filter: 0, wave: false, placeable: false },
    BlockDef { name: "Wooden Door", shape: Model, tex: [t::DOOR_TOP, t::DOOR_ICON, t::DOOR_LOW], solid: true, opaque: false, light: 0, filter: 0, wave: false, placeable: false },
    BlockDef { name: "Wooden Door", shape: Model, tex: [t::DOOR_TOP, t::DOOR_ICON, t::DOOR_LOW], solid: true, opaque: false, light: 0, filter: 0, wave: false, placeable: false },
    BlockDef { name: "Wooden Door", shape: Model, tex: [t::DOOR_TOP, t::DOOR_ICON, t::DOOR_LOW], solid: false, opaque: false, light: 0, filter: 0, wave: false, placeable: false },
    BlockDef { name: "Wooden Door", shape: Model, tex: [t::DOOR_TOP, t::DOOR_ICON, t::DOOR_LOW], solid: false, opaque: false, light: 0, filter: 0, wave: false, placeable: false },
    BlockDef { name: "Clay Roof", shape: Model, tex: [t::ROOF, t::ROOF, t::ROOF], solid: true, opaque: false, light: 0, filter: 15, wave: false, placeable: true },
    BlockDef { name: "Clay Roof", shape: Model, tex: [t::ROOF, t::ROOF, t::ROOF], solid: true, opaque: false, light: 0, filter: 15, wave: false, placeable: false },
    BlockDef { name: "Clay Roof", shape: Model, tex: [t::ROOF, t::ROOF, t::ROOF], solid: true, opaque: false, light: 0, filter: 15, wave: false, placeable: false },
    BlockDef { name: "Clay Roof", shape: Model, tex: [t::ROOF, t::ROOF, t::ROOF], solid: true, opaque: false, light: 0, filter: 15, wave: false, placeable: false },
    BlockDef { name: "Clay Roof Ridge", shape: Model, tex: [t::ROOF, t::ROOF, t::ROOF], solid: true, opaque: false, light: 0, filter: 15, wave: false, placeable: true },
    BlockDef { name: "Clay Roof Ridge", shape: Model, tex: [t::ROOF, t::ROOF, t::ROOF], solid: true, opaque: false, light: 0, filter: 15, wave: false, placeable: false },
    BlockDef { name: "Thatch Roof", shape: Model, tex: [t::THATCH, t::THATCH, t::THATCH], solid: true, opaque: false, light: 0, filter: 15, wave: false, placeable: true },
    BlockDef { name: "Thatch Roof", shape: Model, tex: [t::THATCH, t::THATCH, t::THATCH], solid: true, opaque: false, light: 0, filter: 15, wave: false, placeable: false },
    BlockDef { name: "Thatch Roof", shape: Model, tex: [t::THATCH, t::THATCH, t::THATCH], solid: true, opaque: false, light: 0, filter: 15, wave: false, placeable: false },
    BlockDef { name: "Thatch Roof", shape: Model, tex: [t::THATCH, t::THATCH, t::THATCH], solid: true, opaque: false, light: 0, filter: 15, wave: false, placeable: false },
    BlockDef { name: "Thatch Roof Ridge", shape: Model, tex: [t::THATCH, t::THATCH, t::THATCH], solid: true, opaque: false, light: 0, filter: 15, wave: false, placeable: true },
    BlockDef { name: "Thatch Roof Ridge", shape: Model, tex: [t::THATCH, t::THATCH, t::THATCH], solid: true, opaque: false, light: 0, filter: 15, wave: false, placeable: false },
    BlockDef { name: "Slate Roof", shape: Model, tex: [t::SLATE, t::SLATE, t::SLATE], solid: true, opaque: false, light: 0, filter: 15, wave: false, placeable: true },
    BlockDef { name: "Slate Roof", shape: Model, tex: [t::SLATE, t::SLATE, t::SLATE], solid: true, opaque: false, light: 0, filter: 15, wave: false, placeable: false },
    BlockDef { name: "Slate Roof", shape: Model, tex: [t::SLATE, t::SLATE, t::SLATE], solid: true, opaque: false, light: 0, filter: 15, wave: false, placeable: false },
    BlockDef { name: "Slate Roof", shape: Model, tex: [t::SLATE, t::SLATE, t::SLATE], solid: true, opaque: false, light: 0, filter: 15, wave: false, placeable: false },
    BlockDef { name: "Slate Roof Ridge", shape: Model, tex: [t::SLATE, t::SLATE, t::SLATE], solid: true, opaque: false, light: 0, filter: 15, wave: false, placeable: true },
    BlockDef { name: "Slate Roof Ridge", shape: Model, tex: [t::SLATE, t::SLATE, t::SLATE], solid: true, opaque: false, light: 0, filter: 15, wave: false, placeable: false },
    BlockDef { name: "Chimney", shape: Model, tex: [t::CHIMNEY, t::CHIMNEY, t::CHIMNEY], solid: true, opaque: false, light: 0, filter: 15, wave: false, placeable: true },
    BlockDef { name: "Chimney Top", shape: Model, tex: [t::CHIMNEY, t::CHIMNEY, t::CHIMNEY], solid: true, opaque: false, light: 0, filter: 15, wave: false, placeable: true },
    d("Ash", Cube, [t::ASH, t::ASH, t::ASH], true, true, 0, 0, false),
    d("Scoria", Cube, [t::SCORIA; 3], true, true, 0, 0, false),
    d("Charred Log", Cube, [t::CHARRED_TOP, t::CHARRED, t::CHARRED_TOP], true, true, 0, 0, false),
    d("Dead Grass", Cube, [t::DEAD_GRASS_TOP, t::DEAD_GRASS_SIDE, t::DIRT], true, true, 0, 0, false),
    d("Dead Log", Cube, [t::DEAD_LOG_TOP, t::DEAD_LOG, t::DEAD_LOG_TOP], true, true, 0, 0, false),
    d("Dead Leaves", Cube, [t::DEAD_LEAVES; 3], true, false, 0, 1, true),
    d("Withered Grass", Cross, [t::WITHERED; 3], false, false, 0, 0, true),
    d("Cracked Bricks", Cube, [t::CRACKED_BRICKS; 3], true, true, 0, 0, false),
    d("Chest", Model, [t::WCHEST_TOP, t::WCHEST_SIDE, t::WCHEST_TOP], true, false, 0, 0, false),
    d("Sulfur", Cube, [t::SULFUR; 3], true, true, 0, 0, false),
    d("Wet Farmland", Cube, [t::FARMLAND_WET, t::DIRT, t::DIRT], true, true, 0, 0, false),
    BlockDef { name: "Wheat Sprouts", shape: Cross, tex: [t::WHEAT_S0; 3], solid: false, opaque: false, light: 0, filter: 0, wave: true, placeable: false },
    BlockDef { name: "Young Wheat", shape: Cross, tex: [t::WHEAT_S1; 3], solid: false, opaque: false, light: 0, filter: 0, wave: true, placeable: false },
    BlockDef { name: "Green Wheat", shape: Cross, tex: [t::WHEAT_S2; 3], solid: false, opaque: false, light: 0, filter: 0, wave: true, placeable: false },
    BlockDef { name: "Carrot Sprouts", shape: Cross, tex: [t::CARROT_S0; 3], solid: false, opaque: false, light: 0, filter: 0, wave: true, placeable: false },
    BlockDef { name: "Young Carrots", shape: Cross, tex: [t::CARROT_S1; 3], solid: false, opaque: false, light: 0, filter: 0, wave: true, placeable: false },
    BlockDef { name: "Growing Carrots", shape: Cross, tex: [t::CARROT_S2; 3], solid: false, opaque: false, light: 0, filter: 0, wave: true, placeable: false },
    BlockDef { name: "Carrots", shape: Cross, tex: [t::CARROT_S3; 3], solid: false, opaque: false, light: 0, filter: 0, wave: true, placeable: false },
    d("Furnace", Cube, [t::FURNACE_TOP, t::FURNACE_SIDE, t::FURNACE_TOP], true, true, 0, 0, false),
    BlockDef { name: "Furnace", shape: Cube, tex: [t::FURNACE_TOP, t::FURNACE_LIT, t::FURNACE_TOP], solid: true, opaque: true, light: 13, filter: 0, wave: false, placeable: false },
    d("Wool", Cube, [t::WHITE_WOOL; 3], true, true, 0, 0, false),
    d("Stone Bricks", Cube, [t::STONE_BRICKS; 3], true, true, 0, 0, false),
    d("Red Painted Planks", Cube, [t::PAINTED0; 3], true, true, 0, 0, false),
    d("Blue Painted Planks", Cube, [t::PAINTED0 + 1; 3], true, true, 0, 0, false),
    d("Green Painted Planks", Cube, [t::PAINTED0 + 2; 3], true, true, 0, 0, false),
    d("Red Wool", Cube, [t::WOOL0; 3], true, true, 0, 0, false),
    d("Orange Wool", Cube, [t::WOOL0 + 1; 3], true, true, 0, 0, false),
    d("Yellow Wool", Cube, [t::WOOL0 + 2; 3], true, true, 0, 0, false),
    d("Green Wool", Cube, [t::WOOL0 + 3; 3], true, true, 0, 0, false),
    d("Blue Wool", Cube, [t::WOOL0 + 4; 3], true, true, 0, 0, false),
    d("Purple Wool", Cube, [t::WOOL0 + 5; 3], true, true, 0, 0, false),
    d("Black Wool", Cube, [t::WOOL0 + 6; 3], true, true, 0, 0, false),
    d("Pink Wool", Cube, [t::WOOL0 + 7; 3], true, true, 0, 0, false),
    BlockDef { name: "Cobblestone Stairs", shape: Model, tex: [t::COBBLE; 3], solid: true, opaque: false, light: 0, filter: 0, wave: false, placeable: true },
    BlockDef { name: "Cobblestone Stairs", shape: Model, tex: [t::COBBLE; 3], solid: true, opaque: false, light: 0, filter: 0, wave: false, placeable: false },
    BlockDef { name: "Cobblestone Stairs", shape: Model, tex: [t::COBBLE; 3], solid: true, opaque: false, light: 0, filter: 0, wave: false, placeable: false },
    BlockDef { name: "Cobblestone Stairs", shape: Model, tex: [t::COBBLE; 3], solid: true, opaque: false, light: 0, filter: 0, wave: false, placeable: false },
    BlockDef { name: "Stone Brick Stairs", shape: Model, tex: [t::STONE_BRICKS; 3], solid: true, opaque: false, light: 0, filter: 0, wave: false, placeable: true },
    BlockDef { name: "Stone Brick Stairs", shape: Model, tex: [t::STONE_BRICKS; 3], solid: true, opaque: false, light: 0, filter: 0, wave: false, placeable: false },
    BlockDef { name: "Stone Brick Stairs", shape: Model, tex: [t::STONE_BRICKS; 3], solid: true, opaque: false, light: 0, filter: 0, wave: false, placeable: false },
    BlockDef { name: "Stone Brick Stairs", shape: Model, tex: [t::STONE_BRICKS; 3], solid: true, opaque: false, light: 0, filter: 0, wave: false, placeable: false },
    BlockDef { name: "Plank Stairs", shape: Model, tex: [t::PLANKS; 3], solid: true, opaque: false, light: 0, filter: 0, wave: false, placeable: true },
    BlockDef { name: "Plank Stairs", shape: Model, tex: [t::PLANKS; 3], solid: true, opaque: false, light: 0, filter: 0, wave: false, placeable: false },
    BlockDef { name: "Plank Stairs", shape: Model, tex: [t::PLANKS; 3], solid: true, opaque: false, light: 0, filter: 0, wave: false, placeable: false },
    BlockDef { name: "Plank Stairs", shape: Model, tex: [t::PLANKS; 3], solid: true, opaque: false, light: 0, filter: 0, wave: false, placeable: false },
    BlockDef { name: "Dark Plank Stairs", shape: Model, tex: [t::DARK_PLANKS; 3], solid: true, opaque: false, light: 0, filter: 0, wave: false, placeable: true },
    BlockDef { name: "Dark Plank Stairs", shape: Model, tex: [t::DARK_PLANKS; 3], solid: true, opaque: false, light: 0, filter: 0, wave: false, placeable: false },
    BlockDef { name: "Dark Plank Stairs", shape: Model, tex: [t::DARK_PLANKS; 3], solid: true, opaque: false, light: 0, filter: 0, wave: false, placeable: false },
    BlockDef { name: "Dark Plank Stairs", shape: Model, tex: [t::DARK_PLANKS; 3], solid: true, opaque: false, light: 0, filter: 0, wave: false, placeable: false },
    BlockDef { name: "Cobblestone Slab", shape: Model, tex: [t::COBBLE; 3], solid: true, opaque: false, light: 0, filter: 0, wave: false, placeable: true },
    BlockDef { name: "Stone Brick Slab", shape: Model, tex: [t::STONE_BRICKS; 3], solid: true, opaque: false, light: 0, filter: 0, wave: false, placeable: true },
    BlockDef { name: "Plank Slab", shape: Model, tex: [t::PLANKS; 3], solid: true, opaque: false, light: 0, filter: 0, wave: false, placeable: true },
    BlockDef { name: "Dark Plank Slab", shape: Model, tex: [t::DARK_PLANKS; 3], solid: true, opaque: false, light: 0, filter: 0, wave: false, placeable: true },
    BlockDef { name: "Cobblestone Wall", shape: Model, tex: [t::COBBLE; 3], solid: true, opaque: false, light: 0, filter: 0, wave: false, placeable: true },
    BlockDef { name: "Cobblestone Wall", shape: Model, tex: [t::COBBLE; 3], solid: true, opaque: false, light: 0, filter: 0, wave: false, placeable: false },
    BlockDef { name: "Stone Brick Wall", shape: Model, tex: [t::STONE_BRICKS; 3], solid: true, opaque: false, light: 0, filter: 0, wave: false, placeable: true },
    BlockDef { name: "Stone Brick Wall", shape: Model, tex: [t::STONE_BRICKS; 3], solid: true, opaque: false, light: 0, filter: 0, wave: false, placeable: false },
    BlockDef { name: "Aether Portal", shape: Cube, tex: [t::PORTAL; 3], solid: false, opaque: false, light: 13, filter: 0, wave: false, placeable: true },
    d("Skystone", Cube, [t::SKYSTONE; 3], true, true, 0, 0, false),
    BlockDef { name: "Cloud", shape: Cube, tex: [t::CLOUD; 3], solid: true, opaque: false, light: 0, filter: 1, wave: false, placeable: true },
    BlockDef { name: "Gravestone", shape: Model, tex: [t::GRAVE; 3], solid: true, opaque: false, light: 0, filter: 0, wave: false, placeable: false },
    d("Skygrass", Cube, [t::SKYGRASS_TOP, t::SKYGRASS_SIDE, t::SKYSTONE], true, true, 0, 0, false),
    d("Zephyr Ore", Cube, [t::SKY_ORE; 3], true, true, 5, 0, false),
    BlockDef { name: "Cobweb", shape: Cross, tex: [t::COBWEB; 3], solid: false, opaque: false, light: 0, filter: 0, wave: false, placeable: true },
    d("Rose Lumen Moss", Cube, [t::MOSS_PINK; 3], true, true, 10, 0, false),
    d("Teal Lumen Moss", Cube, [t::MOSS_TEAL; 3], true, true, 10, 0, false),
    d("Glowcap Stem", Cube, [t::STEM_TOP, t::STEM, t::STEM_TOP], true, true, 0, 0, false),
    d("Magenta Glowcap", Cube, [t::CAP0; 3], true, true, 12, 0, false),
    d("Cyan Glowcap", Cube, [t::CAP0 + 1; 3], true, true, 12, 0, false),
    d("Amber Glowcap", Cube, [t::CAP0 + 2; 3], true, true, 12, 0, false),
    d("Violet Lumen Bloom", Cross, [t::BLOOM0; 3], false, false, 9, 0, true),
    d("Azure Lumen Bloom", Cross, [t::BLOOM0 + 1; 3], false, false, 9, 0, true),
    d("Golden Lumen Bloom", Cross, [t::BLOOM0 + 2; 3], false, false, 9, 0, true),
    d("Festive Fir", Cube, [t::XMAS_LEAVES; 3], true, false, 6, 1, true),
    d("Present", Cube, [t::GIFT_TOP, t::GIFT_SIDE, t::GIFT_TOP], true, true, 0, 0, false),
    BlockDef { placeable: false, ..d("Fire", Cross, [t::FIRE; 3], false, false, 15, 0, true) },
    d("Charred Planks", Cube, [t::CHARRED_PLANKS; 3], true, true, 0, 0, false),
    d("Scorched Leaves", Cube, [t::SCORCHED_LEAVES; 3], true, false, 0, 0, false),
    BlockDef { placeable: false, ..d("Burning Log", Cube, [t::SMOLDER_LOG_TOP, t::SMOLDER_LOG, t::SMOLDER_LOG_TOP], true, true, 7, 0, false) },
    BlockDef { placeable: false, ..d("Burning Planks", Cube, [t::SMOLDER_PLANKS; 3], true, true, 7, 0, false) },
    d("Palm Log", Cube, [t::LOG_TOP, t::PALM_LOG, t::LOG_TOP], true, true, 0, 0, false),
    d("Palm Fronds", Cube, [t::PALM_LEAVES; 3], true, false, 0, 1, true),
    d("Redwood Log", Cube, [t::REDWOOD_TOP, t::REDWOOD_LOG, t::REDWOOD_TOP], true, true, 0, 0, false),
    d("Willow Leaves", Cube, [t::WILLOW_LEAVES; 3], true, false, 0, 1, true),
    d("Plum Leaves", Cube, [t::PLUM_LEAVES; 3], true, false, 0, 1, true),
    d("Rust Grass", Cube, [t::RUST_TOP, t::RUST_SIDE, t::DIRT], true, true, 0, 0, false),
    d("Leaf Litter", Cube, [t::LEAF_LITTER, t::RUST_SIDE, t::DIRT], true, true, 0, 0, false),
    d("Sinter", Cube, [t::SINTER; 3], true, true, 0, 0, false),
    d("Yellow Mineral Crust", Cube, [t::MINERAL_YELLOW; 3], true, true, 0, 0, false),
    d("Orange Mineral Crust", Cube, [t::MINERAL_ORANGE; 3], true, true, 0, 0, false),
    d("Red Mineral Crust", Cube, [t::MINERAL_RED; 3], true, true, 0, 0, false),
    d("Glowing Blue Cap", Cube, [t::BLUE_CAP; 3], true, true, 12, 0, false),
    d("Giant Flower Stem", Cube, [t::GIANT_STEM; 3], true, true, 0, 0, false),
    d("White Giant Petal", Cube, [t::PETAL_WHITE; 3], true, true, 0, 0, false),
    d("Pink Giant Petal", Cube, [t::PETAL_PINK; 3], true, true, 0, 0, false),
    d("Yellow Giant Petal", Cube, [t::PETAL_YELLOW; 3], true, true, 0, 0, false),
    d("Lily Pad", Model, [t::LILY; 3], false, false, 0, 0, false),
    d("Lotus", Model, [t::LILY; 3], false, false, 0, 0, false),
    d("Seashell", Model, [t::DECOR; 3], false, false, 0, 0, false),
    d("Cattail", Model, [t::DECOR; 3], false, false, 0, 0, true),
    d("Giant Clover Leaf", Model, [t::DECOR; 3], false, false, 0, 0, false),
    d("Mud", Cube, [t::MUD; 3], true, true, 0, 0, false),
    BlockDef { placeable: false, ..d("Torch", Model, [t::TORCH; 3], false, false, 14, 0, false) },
    BlockDef { placeable: false, ..d("Torch", Model, [t::TORCH; 3], false, false, 14, 0, false) },
    BlockDef { placeable: false, ..d("Torch", Model, [t::TORCH; 3], false, false, 14, 0, false) },
    BlockDef { placeable: false, ..d("Torch", Model, [t::TORCH; 3], false, false, 14, 0, false) },
];

const fn flow_w(name: &'static str) -> BlockDef {
    BlockDef { name, shape: Liquid, tex: [t::WATER; 3], solid: false, opaque: false, light: 0, filter: 2, wave: false, placeable: false }
}
const fn flow_l() -> BlockDef {
    BlockDef { name: "Flowing Lava", shape: Liquid, tex: [t::LAVA; 3], solid: false, opaque: false, light: 13, filter: 3, wave: false, placeable: false }
}

/// (kind, level): kind 0 = water, 1 = lava. Sources have level 8 (water) / 4 (lava).
pub fn liquid(id: BlockId) -> Option<(u8, u8)> {
    match id {
        WATER => Some((0, 8)),
        LAVA => Some((1, 4)),
        x if (WATER_FLOW..WATER_FLOW + 7).contains(&x) => Some((0, x - WATER_FLOW + 1)),
        x if (LAVA_FLOW..LAVA_FLOW + 3).contains(&x) => Some((1, x - LAVA_FLOW + 1)),
        _ => None,
    }
}
pub fn liquid_block(kind: u8, level: u8) -> BlockId {
    match (kind, level) {
        (0, 8) => WATER,
        (1, 4) => LAVA,
        (0, l) => WATER_FLOW + l.clamp(1, 7) - 1,
        (_, l) => LAVA_FLOW + l.clamp(1, 3) - 1,
    }
}
pub fn is_water(id: BlockId) -> bool {
    matches!(liquid(id), Some((0, _)))
}
pub fn is_lava(id: BlockId) -> bool {
    matches!(liquid(id), Some((1, _)))
}
/// small non-solid things (plants, torches) that get replaced / washed away
pub fn is_decor(id: BlockId) -> bool {
    matches!(def(id).shape, Shape::Cross | Shape::Model)
}

/// colour of emitted light (multiplied by the light level)
pub fn light_color(id: BlockId) -> [f32; 3] {
    match id {
        LANTERN => [1.0, 0.74, 0.42],
        FURNACE_LIT => [1.0, 0.58, 0.25],
        PORTAL => [0.7, 0.5, 1.0],
        SKY_ORE => [0.5, 0.9, 1.0],
        MOSS_PINK => [1.0, 0.45, 0.8],
        MOSS_TEAL => [0.3, 1.0, 0.85],
        187 | 190 => [1.0, 0.35, 0.9],
        188 | 191 => [0.3, 0.85, 1.0],
        189 | 192 => [1.0, 0.75, 0.3],
        TORCH | WALL_TORCH..=WALL_TORCH_LAST => [1.0, 0.66, 0.32],
        LAVA | 54 | 55 | 56 => [1.0, 0.42, 0.12],
        CRYSTAL | CRYSTAL_SHARD => [0.62, 0.55, 1.0],
        AETHER_ORE => [0.35, 0.95, 1.0],
        AETHER_LEAVES => [0.35, 0.9, 1.0],
        GLOW_SHROOM | GLOW_VINES => [0.3, 1.0, 0.78],
        MAGMA => [1.0, 0.4, 0.1],
        FIRE => [1.0, 0.62, 0.25],
        BLUE_CAP => [0.35, 0.62, 1.0],
        SMOLDER_LOG | SMOLDER_PLANKS => [1.0, 0.42, 0.12],
        AMETHYST => [0.75, 0.4, 1.0],
        _ => [1.0, 0.8, 0.6],
    }
}

/// leaf blocks get bushy 3D tufts
pub fn tuft_tile(id: BlockId) -> Option<u8> {
    match id {
        OAK_LEAVES => Some(t::OAK_TUFT),
        BIRCH_LEAVES => Some(t::BIRCH_TUFT),
        PINE_LEAVES | XMAS_LEAVES => Some(t::PINE_TUFT),
        PALM_LEAVES => Some(t::PALM_LEAVES),
        WILLOW_LEAVES => Some(t::WILLOW_LEAVES),
        PLUM_LEAVES => Some(t::PLUM_LEAVES),
        AETHER_LEAVES => Some(t::AETHER_TUFT),
        _ => None,
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Mat {
    Grass,
    Dirt,
    Stone,
    Wood,
    Sand,
    Snow,
    Glass,
    Leaves,
    Crystal,
    Liquid,
}

pub fn material(id: BlockId) -> Mat {
    match id {
        GRASS | SNOW_GRASS | CRYSTAL_GRASS | TALL_GRASS | FLOWER_RED | FLOWER_YELLOW | DEAD_BUSH | CAVE_MOSS | GLOW_VINES | GLOW_SHROOM => Mat::Grass,
        DIRT | GRAVEL | FARMLAND_WET => Mat::Dirt,
        WHEAT_0..=CARROTS | WOOL_BLOCK | WOOL0..=152 | CLOUD | SKYGRASS | COBWEB | MOSS_PINK | MOSS_TEAL | BLOOM0..=192 => Mat::Grass,
        GLOWCAP_STEM..=189 => Mat::Wood,
        PAINTED0..=144 | 159..=168 | 171 | 172 => Mat::Wood,
        PORTAL => Mat::Crystal,
        DEAD_GRASS | WITHERED_GRASS => Mat::Grass,
        ASH => Mat::Sand,
        CHARRED_LOG | DEAD_LOG | CHEST | ANCIENT_CHEST => Mat::Wood,
        DEAD_LEAVES | SCORCHED_LEAVES | PALM_LEAVES | WILLOW_LEAVES | PLUM_LEAVES | PETAL_WHITE | PETAL_PINK | PETAL_YELLOW => Mat::Leaves,
        PALM_LOG | REDWOOD_LOG | GIANT_STEM => Mat::Wood,
        RUST_GRASS | LEAF_LITTER | LILY_PAD | LOTUS | CATTAIL | CLOVER => Mat::Grass,
        MUD => Mat::Dirt,
        SHELL => Mat::Stone,
        CHARRED_PLANKS | SMOLDER_LOG | SMOLDER_PLANKS => Mat::Wood,
        FIRE => Mat::Grass,
        OAK_LOG | BIRCH_LOG | PINE_LOG | AETHER_LOG | PLANKS | CACTUS | TORCH | WALL_TORCH..=WALL_TORCH_LAST | DOOR..=DOOR_LAST => Mat::Wood,
        106..=111 => Mat::Grass,
        ROOF0..=ROOF_LAST | CHIMNEY | CHIMNEY_TOP => Mat::Stone,
        SAND | SANDSTONE => Mat::Sand,
        SNOW => Mat::Snow,
        GLASS | ICE => Mat::Glass,
        OAK_LEAVES | BIRCH_LEAVES | PINE_LEAVES | AETHER_LEAVES | XMAS_LEAVES => Mat::Leaves,
        CRYSTAL | CRYSTAL_SHARD | AETHER_ORE | LANTERN => Mat::Crystal,
        WATER | LAVA | 47..=56 => Mat::Liquid,
        _ => Mat::Stone,
    }
}

#[inline]
pub fn def(id: BlockId) -> &'static BlockDef {
    // a block from a newer version of the game (a friend's world, a newer host) shows as stone
    // instead of crashing
    BLOCKS.get(id as usize).unwrap_or(&BLOCKS[STONE as usize])
}

/// Tiles whose pixels glow by themselves (fullbright in the shader)
pub fn tile_emissive(tile: u8) -> bool {
    matches!(tile, t::MAGMA | t::AMETHYST | t::CRYSTAL | t::LANTERN | t::LANTERN_TOP | t::AETHER_ORE | t::GLOW_SHROOM | t::TORCH | t::LAVA | t::GLOW_VINES | t::CRYSTAL_SHARD | t::FURNACE_LIT | t::PORTAL | t::CAP0 | 218 | 219 | t::BLOOM0 | 221 | 222 | t::MOSS_PINK | t::MOSS_TEAL | t::FIRE | t::SMOLDER_LOG | t::SMOLDER_LOG_TOP | t::SMOLDER_PLANKS | t::BLUE_CAP)
}

/// Default hotbar
pub const HOTBAR_DEFAULT: [BlockId; 9] = [
    TORCH, COBBLE, PLANKS, OAK_LOG, GLASS, BRICKS, LANTERN, CRYSTAL, OAK_LEAVES,
];
