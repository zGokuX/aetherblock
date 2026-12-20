// Survival mode: items and tools, the inventory, crafting recipes, what a block drops and
// how long it takes to break, plus the player's health.
use crate::blocks::*;

/// an item: block ids (< 256) are the blocks themselves, pure items start at 1000
/// (before v0.31 items started at 200: old saves are converted with `migrate_item`)
pub type Item = u16;

pub const STICK: Item = 1000;
pub const WOOD_PICK: Item = 1001;
pub const STONE_PICK: Item = 1002;
pub const IRON_PICK: Item = 1003;
pub const WOOD_AXE: Item = 1004;
pub const STONE_AXE: Item = 1005;
pub const IRON_AXE: Item = 1006;
pub const WOOD_SWORD: Item = 1007;
pub const STONE_SWORD: Item = 1008;
pub const IRON_SWORD: Item = 1009;
pub const WOOD_SHOVEL: Item = 1010;
pub const STONE_SHOVEL: Item = 1011;
pub const COAL: Item = 1020;
pub const IRON_INGOT: Item = 1021;
pub const GOLD_INGOT: Item = 1022;
pub const AETHER_SHARD: Item = 1023;
pub const APPLE: Item = 1030;
pub const BREAD: Item = 1031;
pub const WHEAT_ITEM: Item = 1032;
pub const WOOD_HOE: Item = 1012;
pub const STONE_HOE: Item = 1013;
pub const IRON_HOE: Item = 1014;
pub const IRON_SHOVEL: Item = 1015;
pub const SEEDS: Item = 1033;
pub const CARROT: Item = 1034;
pub const RAW_BEEF: Item = 1035;
pub const STEAK: Item = 1036;
pub const RAW_PORK: Item = 1037;
pub const COOKED_PORK: Item = 1038;
pub const RAW_MUTTON: Item = 1039;
pub const COOKED_MUTTON: Item = 1040;
pub const RAW_CHICKEN: Item = 1041;
pub const COOKED_CHICKEN: Item = 1042;
pub const EGG: Item = 1043;
pub const LEATHER: Item = 1044;
pub const FEATHER: Item = 1045;
pub const SADDLE: Item = 1046;
pub const MAP: Item = 1047;
pub const COMPASS: Item = 1048;
pub const SHEARS: Item = 1049;
pub const SILK: Item = 1050;
pub const EMBER: Item = 1051;
// armour: helmet, chestplate, leggings, boots for leather, iron and zephyrite
pub const ARMOR0: Item = 1052;
pub const ARMOR_LAST: Item = 1063;
pub const SHIELD: Item = 1064;
pub const BOW: Item = 1065;
pub const ARROW: Item = 1066;
pub const RAW_FISH: Item = 1067;
pub const COOKED_FISH: Item = 1068;
pub const FISHING_ROD: Item = 1069;
pub const BOAT: Item = 1070;
pub const HEART_OF_MAGMA: Item = 1071;
pub const ZEPHYRITE: Item = 1072;
pub const FLINT_AND_STEEL: Item = 1073;
/// the range of items (not blocks)
pub const FIRST_ITEM: Item = 1000;
pub const LAST_ITEM: Item = FLINT_AND_STEEL;

/// armour piece: (slot 0 head .. 3 feet, material 1 leather / 2 iron / 3 zephyrite, protection points)
pub fn armor(i: Item) -> Option<(usize, u8, f32)> {
    if !(ARMOR0..=ARMOR_LAST).contains(&i) {
        return None;
    }
    let k = (i - ARMOR0) as usize;
    let (slot, mat) = (k % 4, (k / 4) as u8 + 1);
    let pts = [[1.0, 3.0, 2.0, 1.0], [2.0, 6.0, 5.0, 2.0], [3.0, 8.0, 6.0, 3.0]][mat as usize - 1][slot];
    Some((slot, mat, pts))
}

pub const SLOTS: usize = 36;
pub const MAX_HEALTH: f32 = 20.0;
pub const MAX_AIR: f32 = 10.0;

/// saves written before v0.31 numbered items from 200: move them to their new numbers
pub fn migrate_item(i: Item) -> Item {
    if (200..1000).contains(&i) {
        i + 800
    } else {
        i
    }
}

/// marks inventory / chest text written with the new item numbers
pub const ITEMS_V2: &str = "v2";

pub fn is_block(i: Item) -> bool {
    i > 0 && (i as usize) < NUM_BLOCKS
}

pub fn name(i: Item) -> &'static str {
    if is_block(i) {
        return def(i as BlockId).name;
    }
    match i {
        STICK => "Stick",
        WOOD_PICK => "Wooden Pickaxe",
        STONE_PICK => "Stone Pickaxe",
        IRON_PICK => "Iron Pickaxe",
        WOOD_AXE => "Wooden Axe",
        STONE_AXE => "Stone Axe",
        IRON_AXE => "Iron Axe",
        WOOD_SWORD => "Wooden Sword",
        STONE_SWORD => "Stone Sword",
        IRON_SWORD => "Iron Sword",
        WOOD_SHOVEL => "Wooden Shovel",
        STONE_SHOVEL => "Stone Shovel",
        COAL => "Coal",
        IRON_INGOT => "Iron Ingot",
        GOLD_INGOT => "Gold Ingot",
        AETHER_SHARD => "Aether Shard",
        APPLE => "Apple",
        BREAD => "Bread",
        WHEAT_ITEM => "Wheat",
        WOOD_HOE => "Wooden Hoe",
        STONE_HOE => "Stone Hoe",
        IRON_HOE => "Iron Hoe",
        IRON_SHOVEL => "Iron Shovel",
        SEEDS => "Wheat Seeds",
        CARROT => "Carrot",
        RAW_BEEF => "Raw Beef",
        STEAK => "Steak",
        RAW_PORK => "Raw Pork",
        COOKED_PORK => "Roast Pork",
        RAW_MUTTON => "Raw Mutton",
        COOKED_MUTTON => "Cooked Mutton",
        RAW_CHICKEN => "Raw Chicken",
        COOKED_CHICKEN => "Roast Chicken",
        EGG => "Egg",
        LEATHER => "Leather",
        FEATHER => "Feather",
        SADDLE => "Saddle",
        MAP => "Map",
        COMPASS => "Compass",
        SHEARS => "Shears",
        SILK => "Crawler Silk",
        EMBER => "Living Ember",
        1052 => "Leather Cap",
        1053 => "Leather Tunic",
        1054 => "Leather Pants",
        1055 => "Leather Boots",
        1056 => "Iron Helmet",
        1057 => "Iron Chestplate",
        1058 => "Iron Leggings",
        1059 => "Iron Boots",
        1060 => "Zephyrite Helmet",
        1061 => "Zephyrite Chestplate",
        1062 => "Zephyrite Leggings",
        1063 => "Zephyrite Boots",
        SHIELD => "Shield",
        BOW => "Bow",
        ARROW => "Arrow",
        RAW_FISH => "Raw Fish",
        COOKED_FISH => "Cooked Fish",
        FISHING_ROD => "Fishing Rod",
        BOAT => "Boat",
        HEART_OF_MAGMA => "Heart of Magma",
        ZEPHYRITE => "Zephyrite",
        FLINT_AND_STEEL => "Flint and Steel",
        _ => "?",
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tool {
    None,
    Pick,
    Axe,
    Sword,
    Shovel,
    Hoe,
    Shears,
}

/// (tool kind, tier 1 wood / 2 stone / 3 iron)
pub fn tool(i: Item) -> (Tool, u8) {
    match i {
        WOOD_PICK => (Tool::Pick, 1),
        STONE_PICK => (Tool::Pick, 2),
        IRON_PICK => (Tool::Pick, 3),
        WOOD_AXE => (Tool::Axe, 1),
        STONE_AXE => (Tool::Axe, 2),
        IRON_AXE => (Tool::Axe, 3),
        WOOD_SWORD => (Tool::Sword, 1),
        STONE_SWORD => (Tool::Sword, 2),
        IRON_SWORD => (Tool::Sword, 3),
        WOOD_SHOVEL => (Tool::Shovel, 1),
        STONE_SHOVEL => (Tool::Shovel, 2),
        IRON_SHOVEL => (Tool::Shovel, 3),
        WOOD_HOE => (Tool::Hoe, 1),
        STONE_HOE => (Tool::Hoe, 2),
        IRON_HOE => (Tool::Hoe, 3),
        SHEARS => (Tool::Shears, 3),
        _ => (Tool::None, 0),
    }
}

pub fn max_durability(i: Item) -> u16 {
    if let Some((_, mat, _)) = armor(i) {
        return [80, 165, 330][mat as usize - 1];
    }
    match i {
        SHIELD => return 200,
        BOW => return 180,
        FISHING_ROD | FLINT_AND_STEEL => return 64,
        _ => {}
    }
    match tool(i).1 {
        1 => 60,
        2 => 132,
        3 => 251,
        _ => 0,
    }
}

pub fn stack_max(i: Item) -> u16 {
    if tool(i).0 != Tool::None || i == SADDLE || i == MAP || i == COMPASS || armor(i).is_some() || matches!(i, SHIELD | BOW | FISHING_ROD | BOAT | HEART_OF_MAGMA | FLINT_AND_STEEL) {
        1
    } else {
        64
    }
}

/// health restored by eating
pub fn food(i: Item) -> f32 {
    match i {
        APPLE => 4.0,
        BREAD => 7.0,
        CARROT => 3.0,
        RAW_BEEF | RAW_PORK | RAW_MUTTON => 2.0,
        RAW_CHICKEN => 1.5,
        STEAK | COOKED_PORK => 9.0,
        COOKED_MUTTON => 7.0,
        COOKED_CHICKEN => 6.0,
        RAW_FISH => 2.0,
        COOKED_FISH => 6.0,
        _ => 0.0,
    }
}

/// tile of the flat sprite for non-block items
pub fn sprite_tile(i: Item) -> Option<u8> {
    let base = t::ITEM0;
    let k = match i {
        STICK => 0,
        WOOD_PICK => 1,
        STONE_PICK => 2,
        IRON_PICK => 3,
        WOOD_AXE => 4,
        STONE_AXE => 5,
        IRON_AXE => 6,
        WOOD_SWORD => 7,
        STONE_SWORD => 8,
        IRON_SWORD => 9,
        WOOD_SHOVEL => 10,
        STONE_SHOVEL => 11,
        COAL => 12,
        IRON_INGOT => 13,
        GOLD_INGOT => 14,
        AETHER_SHARD => 15,
        APPLE => 16,
        BREAD => 17,
        WHEAT_ITEM => return Some(t::WHEAT),
        WOOD_HOE => 18,
        STONE_HOE => 19,
        IRON_HOE => 20,
        IRON_SHOVEL => 21,
        SEEDS => 22,
        CARROT => 23,
        RAW_BEEF => 24,
        STEAK => 25,
        RAW_PORK => 26,
        COOKED_PORK => 27,
        RAW_MUTTON => 28,
        COOKED_MUTTON => 29,
        RAW_CHICKEN => 30,
        COOKED_CHICKEN => 31,
        EGG => 32,
        LEATHER => 33,
        FEATHER => 34,
        SADDLE => 35,
        MAP => 36,
        COMPASS => 37,
        SHEARS => 38,
        SILK => 39,
        EMBER => 40,
        x if (ARMOR0..=ARMOR_LAST).contains(&x) => 41 + (x - ARMOR0) as usize,
        SHIELD => 53,
        BOW => 54,
        ARROW => 55,
        RAW_FISH => 56,
        COOKED_FISH => 57,
        FISHING_ROD => 58,
        BOAT => 59,
        HEART_OF_MAGMA => 60,
        ZEPHYRITE => 61,
        FLINT_AND_STEEL => 62,
        _ => return None,
    };
    let _ = base;
    Some(crate::atlas::item_tile(k))
}

// ------------------------------------------------------------------ blocks

/// tool that breaks it quickly, and the tier needed to get a drop at all (0 = hand is fine)
fn mining(b: BlockId) -> (Tool, u8, f32) {
    // (tool, tier needed for a drop, hardness)
    match b {
        DIRT | GRASS | SNOW_GRASS | CRYSTAL_GRASS | FARMLAND | FARMLAND_WET | PATH | CAVE_MOSS => (Tool::Shovel, 0, 0.6),
        FURNACE | FURNACE_LIT => (Tool::Pick, 1, 2.5),
        STONE_BRICKS | SKYSTONE => (Tool::Pick, 1, 1.5),
        153..=160 | 169 | 170 | WALL0..=WALL_LAST => (Tool::Pick, 1, 1.5),
        161..=168 | 171 | 172 | PAINTED0..=144 => (Tool::Axe, 0, 2.0),
        WOOL0..=152 => (Tool::Shears, 0, 0.6),
        PORTAL => (Tool::Pick, 0, 3.0),
        CLOUD => (Tool::None, 0, 0.3),
        GRAVE => (Tool::None, 99, f32::INFINITY),
        SKYGRASS => (Tool::Shovel, 0, 0.6),
        SKY_ORE => (Tool::Pick, 3, 3.0),
        WOOL_BLOCK => (Tool::Shears, 0, 0.6),
        WHEAT_0..=CARROTS => (Tool::None, 0, 0.0),
        SAND | GRAVEL | SNOW => (Tool::Shovel, 0, 0.5),
        OAK_LOG | BIRCH_LOG | PINE_LOG | AETHER_LOG | PALM_LOG | REDWOOD_LOG => (Tool::Axe, 0, 2.0),
        GIANT_STEM => (Tool::Axe, 0, 1.0),
        PALM_LEAVES | WILLOW_LEAVES | PLUM_LEAVES => (Tool::None, 0, 0.2),
        PETAL_WHITE | PETAL_PINK | PETAL_YELLOW => (Tool::None, 0, 0.3),
        RUST_GRASS | LEAF_LITTER | MUD => (Tool::Shovel, 0, 0.6),
        SINTER | MINERAL_YELLOW | MINERAL_ORANGE | MINERAL_RED => (Tool::Pick, 0, 1.0),
        BLUE_CAP => (Tool::Axe, 0, 0.5),
        PLANKS | DARK_PLANKS | BOOKSHELF | BARREL | TABLE | FENCE => (Tool::Axe, 0, 2.0),
        CHAIR | BED_HEAD | BED_FOOT => (Tool::Axe, 0, 0.4),
        DOOR..=DOOR_LAST => (Tool::Axe, 0, 1.2),
        CHEST => (Tool::Axe, 0, 2.0),
        DEAD_LOG => (Tool::Axe, 0, 1.6),
        CHARRED_LOG => (Tool::Axe, 0, 0.9),
        // burnt wood is brittle
        CHARRED_PLANKS => (Tool::Axe, 0, 0.6),
        SCORCHED_LEAVES => (Tool::None, 0, 0.1),
        SMOLDER_LOG | SMOLDER_PLANKS => (Tool::Axe, 0, 0.8),
        FIRE => (Tool::None, 0, 0.0),
        DEAD_LEAVES => (Tool::None, 0, 0.2),
        DEAD_GRASS => (Tool::Shovel, 0, 0.6),
        ASH => (Tool::Shovel, 0, 0.5),
        SCORIA | CRACKED_BRICKS | SULFUR => (Tool::Pick, 1, 1.5),
        106..=111 => (Tool::None, 0, 0.6), // thatch roof
        ROOF0..=ROOF_LAST => (Tool::Pick, 0, 1.2),
        CHIMNEY | CHIMNEY_TOP => (Tool::Pick, 1, 2.0),
        OAK_LEAVES | BIRCH_LEAVES | PINE_LEAVES | AETHER_LEAVES => (Tool::None, 0, 0.2),
        HAY | THATCH => (Tool::None, 0, 0.5),
        GLASS | ICE => (Tool::None, 0, 0.3),
        CACTUS => (Tool::None, 0, 0.4),
        STONE | COBBLE | MOSSY_STONE | SANDSTONE | BRICKS | CALCITE | DRIPSTONE | BASALT | MAGMA | ROOF_TILES | PLASTER => (Tool::Pick, 1, 1.5),
        DEEPSLATE | ANCIENT_BRICKS | MOSSY_BRICKS | ANCIENT_PILLAR | GILDED => (Tool::Pick, 1, 3.0),
        COAL_ORE => (Tool::Pick, 1, 3.0),
        IRON_ORE => (Tool::Pick, 2, 3.0),
        GOLD_ORE | AETHER_ORE => (Tool::Pick, 3, 3.0),
        CRYSTAL | AMETHYST => (Tool::Pick, 1, 1.5),
        OBSIDIAN => (Tool::Pick, 3, 25.0),
        STALACTITE | STALAGMITE | CRYSTAL_SHARD | ANCIENT_URN => (Tool::Pick, 0, 0.6),
        ANCIENT_CHEST => (Tool::Axe, 0, 2.5),
        LANTERN | FLOWER_POT => (Tool::Pick, 0, 0.5),
        BEDROCK | WATER | LAVA | 47..=56 => (Tool::None, 99, f32::INFINITY),
        _ if is_decor(b) => (Tool::None, 0, 0.0),
        _ => (Tool::None, 0, 1.0),
    }
}

fn speed(t: u8) -> f32 {
    match t {
        1 => 2.0,
        2 => 4.0,
        3 => 6.0,
        _ => 1.0,
    }
}

/// seconds to break a block with the held item (infinite = unbreakable)
pub fn break_time(b: BlockId, held: Item) -> f32 {
    let (need_tool, need_tier, hard) = mining(b);
    if !hard.is_finite() {
        return f32::INFINITY;
    }
    if hard <= 0.0 {
        return 0.0;
    }
    let (t, tier) = tool(held);
    let right = t == need_tool && t != Tool::None;
    if right {
        hard * 1.5 / speed(tier)
    } else if need_tier > 0 {
        hard * 5.0
    } else {
        hard * 1.5
    }
}

/// what breaking a block gives (with the held item). `r` is a random number 0..1
pub fn drops(b: BlockId, held: Item, r: f32) -> Vec<(Item, u16)> {
    let (need_tool, need_tier, _) = mining(b);
    let (t, tier) = tool(held);
    if need_tier > 0 && (t != need_tool || tier < need_tier) {
        return vec![];
    }
    let one = |i: Item| vec![(i, 1)];
    match b {
        GRASS | SNOW_GRASS | CRYSTAL_GRASS | FARMLAND | FARMLAND_WET | PATH | CAVE_MOSS | DEAD_GRASS | RUST_GRASS | LEAF_LITTER => one(DIRT as Item),
        PALM_LEAVES | WILLOW_LEAVES | PLUM_LEAVES => {
            if r < 0.1 {
                one(STICK)
            } else {
                vec![]
            }
        }
        FURNACE_LIT => one(FURNACE as Item),
        WALL_TORCH..=WALL_TORCH_LAST => one(TORCH as Item),
        STAIRS0..=STAIRS_LAST | WALL0..=WALL_LAST => one(base_variant(b) as Item),
        SKYGRASS => one(SKYSTONE as Item),
        WHEAT_0..=WHEAT_2 => one(SEEDS),
        CARROT_0..=CARROT_2 => one(CARROT),
        CARROTS => vec![(CARROT, 2 + (r * 3.0) as u16)],
        DEAD_LEAVES => {
            if r < 0.15 {
                one(STICK)
            } else {
                vec![]
            }
        }
        WITHERED_GRASS | FIRE => vec![],
        // charcoal is what's left of burnt wood
        CHARRED_PLANKS | SMOLDER_PLANKS => {
            if r < 0.35 {
                one(COAL)
            } else {
                vec![]
            }
        }
        SMOLDER_LOG => one(CHARRED_LOG as Item),
        SCORCHED_LEAVES => {
            if r < 0.1 {
                one(STICK)
            } else {
                vec![]
            }
        }
        STONE | DEEPSLATE => one(COBBLE as Item),
        COAL_ORE => one(COAL),
        // ores have to be smelted in a furnace
        IRON_ORE => one(IRON_ORE as Item),
        GOLD_ORE => one(GOLD_ORE as Item),
        AETHER_ORE => vec![(AETHER_SHARD, 1 + (r * 2.0) as u16)],
        OAK_LEAVES | BIRCH_LEAVES | PINE_LEAVES | AETHER_LEAVES => {
            if r < 0.06 {
                one(APPLE)
            } else if r < 0.12 {
                one(STICK)
            } else {
                vec![]
            }
        }
        GLASS | ICE => vec![],
        TALL_GRASS => {
            if r < 0.14 {
                one(SEEDS)
            } else {
                vec![]
            }
        }
        WHEAT => vec![(WHEAT_ITEM, 1 + (r * 2.0) as u16), (SEEDS, 1 + (r * 2.5) as u16)],
        BED_FOOT => one(BED_HEAD as Item),
        DOOR..=DOOR_LAST => one(DOOR as Item),
        ROOF0..=ROOF_LAST => {
            let (m, sh) = roof_info(b);
            one(roof_id(m, if sh < 4 { 0 } else { 4 }) as Item)
        }
        BEDROCK | WATER | LAVA | 47..=56 => vec![],
        _ => one(b as Item),
    }
}

// ------------------------------------------------------------------ inventory

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Stack {
    pub item: Item,
    pub count: u16,
    /// remaining durability for tools
    pub dur: u16,
}

impl Stack {
    pub fn new(item: Item, count: u16) -> Stack {
        Stack { item, count, dur: max_durability(item) }
    }
}

#[derive(Clone)]
pub struct Inventory {
    pub slots: [Option<Stack>; SLOTS],
    /// stack held by the mouse in the inventory screen
    pub cursor: Option<Stack>,
    /// worn armour: head, body, legs, feet
    pub armor: [Option<Stack>; 4],
}

impl Inventory {
    pub fn new() -> Inventory {
        Inventory { slots: [None; SLOTS], cursor: None, armor: [None; 4] }
    }

    /// add items, hotbar first; returns how many did not fit
    pub fn add(&mut self, item: Item, mut count: u16) -> u16 {
        let max = stack_max(item);
        // fill existing stacks
        for s in self.slots.iter_mut().flatten() {
            if count == 0 {
                break;
            }
            if s.item == item && s.count < max {
                let k = (max - s.count).min(count);
                s.count += k;
                count -= k;
            }
        }
        // then empty slots
        for s in self.slots.iter_mut() {
            if count == 0 {
                break;
            }
            if s.is_none() {
                let k = max.min(count);
                *s = Some(Stack::new(item, k));
                count -= k;
            }
        }
        count
    }

    pub fn count(&self, item: Item) -> u32 {
        self.slots.iter().flatten().filter(|s| s.item == item).map(|s| s.count as u32).sum()
    }

    /// remove up to n items of a kind
    pub fn take(&mut self, item: Item, mut n: u32) {
        for s in self.slots.iter_mut().rev() {
            if n == 0 {
                break;
            }
            if let Some(st) = s {
                if st.item == item {
                    let k = (st.count as u32).min(n);
                    st.count -= k as u16;
                    n -= k;
                    if st.count == 0 {
                        *s = None;
                    }
                }
            }
        }
    }

    /// use one item from a slot
    pub fn consume(&mut self, slot: usize) {
        if let Some(s) = &mut self.slots[slot] {
            s.count -= 1;
            if s.count == 0 {
                self.slots[slot] = None;
            }
        }
    }

    /// wear a tool down; true when it broke
    pub fn wear(&mut self, slot: usize) -> bool {
        if let Some(s) = &mut self.slots[slot] {
            if s.dur > 0 {
                s.dur -= 1;
                if s.dur == 0 {
                    self.slots[slot] = None;
                    return true;
                }
            }
        }
        false
    }

    /// left click on a slot in the inventory screen
    pub fn click(&mut self, slot: usize, right: bool) {
        let mut cur = self.cursor.take();
        click_slot(&mut self.slots[slot], &mut cur, right);
        self.cursor = cur;
    }

    /// add a whole stack keeping its wear; returns how many did not fit
    pub fn add_stack(&mut self, s: Stack) -> u16 {
        if stack_max(s.item) == 1 {
            if let Some(k) = self.slots.iter().position(|x| x.is_none()) {
                self.slots[k] = Some(s);
                return 0;
            }
            return s.count;
        }
        self.add(s.item, s.count)
    }

    // ---- save / load as text: slot:item:count:dur;...
    pub fn to_text(&self) -> String {
        let mut v = Vec::new();
        for (i, s) in self.slots.iter().enumerate() {
            if let Some(s) = s {
                v.push(format!("{}:{}:{}:{}", i, s.item, s.count, s.dur));
            }
        }
        for (k, s) in self.armor.iter().enumerate() {
            if let Some(s) = s {
                v.push(format!("{}:{}:{}:{}", 100 + k, s.item, s.count, s.dur));
            }
        }
        v.insert(0, ITEMS_V2.to_string());
        v.join(";")
    }

    /// protection from all worn armour (0..0.8 of the damage is absorbed)
    pub fn protection(&self) -> f32 {
        let pts: f32 = self.armor.iter().flatten().filter_map(|s| armor(s.item)).map(|a| a.2).sum();
        (pts * 0.04).min(0.8)
    }

    /// armour materials for drawing (0 none, 1 leather, 2 iron, 3 zephyrite) packed 2 bits each
    pub fn armor_code(&self) -> u8 {
        let mut c = 0u8;
        for (k, s) in self.armor.iter().enumerate() {
            if let Some((_, mat, _)) = s.and_then(|s| armor(s.item)) {
                c |= mat << (k * 2);
            }
        }
        c
    }

    /// every worn piece loses a little durability; returns names of pieces that broke
    pub fn wear_armor(&mut self) -> Vec<&'static str> {
        let mut broke = Vec::new();
        for a in self.armor.iter_mut() {
            if let Some(s) = a {
                if s.dur > 1 {
                    s.dur -= 1;
                } else {
                    broke.push(name(s.item));
                    *a = None;
                }
            }
        }
        broke
    }
    pub fn from_text(t: &str) -> Inventory {
        let mut inv = Inventory::new();
        let v2 = t.starts_with(ITEMS_V2);
        for part in t.split(';') {
            let mut f: Vec<u32> = part.split(':').filter_map(|x| x.parse().ok()).collect();
            if !v2 && f.len() == 4 {
                f[1] = migrate_item(f[1] as Item) as u32;
            }
            if f.len() == 4 && (100..104).contains(&f[0]) && f[2] > 0 && armor(f[1] as Item).is_some() {
                inv.armor[f[0] as usize - 100] = Some(Stack { item: f[1] as Item, count: 1, dur: f[3] as u16 });
                continue;
            }
            if f.len() == 4 && (f[0] as usize) < SLOTS && f[2] > 0 {
                let item = f[1] as Item;
                if is_block(item) || sprite_tile(item).is_some() {
                    inv.slots[f[0] as usize] = Some(Stack { item, count: (f[2] as u16).min(stack_max(item)), dur: f[3] as u16 });
                }
            }
        }
        inv
    }
}

// ------------------------------------------------------------------ crafting

pub struct Recipe {
    pub out: Item,
    pub count: u16,
    pub inputs: &'static [(Item, u16)],
}

const PL: Item = PLANKS as Item;
const CB: Item = COBBLE as Item;

pub const RECIPES: &[Recipe] = &[
    Recipe { out: PL, count: 4, inputs: &[(OAK_LOG as Item, 1)] },
    Recipe { out: PL, count: 4, inputs: &[(BIRCH_LOG as Item, 1)] },
    Recipe { out: DARK_PLANKS as Item, count: 4, inputs: &[(PINE_LOG as Item, 1)] },
    Recipe { out: PL, count: 4, inputs: &[(AETHER_LOG as Item, 1)] },
    Recipe { out: PL, count: 4, inputs: &[(PALM_LOG as Item, 1)] },
    Recipe { out: DARK_PLANKS as Item, count: 4, inputs: &[(REDWOOD_LOG as Item, 1)] },
    Recipe { out: STICK, count: 4, inputs: &[(PL, 2)] },
    Recipe { out: STICK, count: 4, inputs: &[(DARK_PLANKS as Item, 2)] },
    Recipe { out: TORCH as Item, count: 4, inputs: &[(STICK, 1), (COAL, 1)] },
    Recipe { out: WOOD_PICK, count: 1, inputs: &[(PL, 3), (STICK, 2)] },
    Recipe { out: WOOD_AXE, count: 1, inputs: &[(PL, 3), (STICK, 2)] },
    Recipe { out: WOOD_SHOVEL, count: 1, inputs: &[(PL, 1), (STICK, 2)] },
    Recipe { out: WOOD_SWORD, count: 1, inputs: &[(PL, 2), (STICK, 1)] },
    Recipe { out: STONE_PICK, count: 1, inputs: &[(CB, 3), (STICK, 2)] },
    Recipe { out: STONE_AXE, count: 1, inputs: &[(CB, 3), (STICK, 2)] },
    Recipe { out: STONE_SHOVEL, count: 1, inputs: &[(CB, 1), (STICK, 2)] },
    Recipe { out: STONE_SWORD, count: 1, inputs: &[(CB, 2), (STICK, 1)] },
    Recipe { out: IRON_PICK, count: 1, inputs: &[(IRON_INGOT, 3), (STICK, 2)] },
    Recipe { out: IRON_AXE, count: 1, inputs: &[(IRON_INGOT, 3), (STICK, 2)] },
    Recipe { out: IRON_SWORD, count: 1, inputs: &[(IRON_INGOT, 2), (STICK, 1)] },
    Recipe { out: BREAD, count: 1, inputs: &[(WHEAT_ITEM, 3)] },
    Recipe { out: HAY as Item, count: 1, inputs: &[(WHEAT_ITEM, 9)] },
    Recipe { out: DOOR as Item, count: 3, inputs: &[(PL, 6)] },
    Recipe { out: DOOR as Item, count: 3, inputs: &[(DARK_PLANKS as Item, 6)] },
    Recipe { out: roof_id(0, 0) as Item, count: 4, inputs: &[(BRICKS as Item, 2)] },
    Recipe { out: roof_id(1, 0) as Item, count: 4, inputs: &[(WHEAT_ITEM, 3)] },
    Recipe { out: roof_id(2, 0) as Item, count: 4, inputs: &[(CB, 3)] },
    Recipe { out: roof_id(0, 4) as Item, count: 2, inputs: &[(roof_id(0, 0) as Item, 2)] },
    Recipe { out: roof_id(1, 4) as Item, count: 2, inputs: &[(roof_id(1, 0) as Item, 2)] },
    Recipe { out: roof_id(2, 4) as Item, count: 2, inputs: &[(roof_id(2, 0) as Item, 2)] },
    Recipe { out: CHIMNEY as Item, count: 2, inputs: &[(CB, 4)] },
    Recipe { out: CHIMNEY_TOP as Item, count: 1, inputs: &[(CHIMNEY as Item, 1), (COAL, 1)] },
    Recipe { out: CHEST as Item, count: 1, inputs: &[(PL, 8)] },
    Recipe { out: PL, count: 2, inputs: &[(DEAD_LOG as Item, 1)] },
    Recipe { out: COAL, count: 1, inputs: &[(CHARRED_LOG as Item, 2)] },
    Recipe { out: TORCH as Item, count: 4, inputs: &[(STICK, 1), (SULFUR as Item, 1)] },
    Recipe { out: TABLE as Item, count: 1, inputs: &[(PL, 4), (STICK, 2)] },
    Recipe { out: CHAIR as Item, count: 2, inputs: &[(PL, 3), (STICK, 2)] },
    Recipe { out: FENCE as Item, count: 3, inputs: &[(PL, 2), (STICK, 4)] },
    Recipe { out: BARREL as Item, count: 1, inputs: &[(PL, 6), (IRON_INGOT, 1)] },
    Recipe { out: BOOKSHELF as Item, count: 1, inputs: &[(PL, 6), (WHEAT_ITEM, 3)] },
    Recipe { out: BED_HEAD as Item, count: 1, inputs: &[(PL, 3), (WHEAT_ITEM, 6)] },
    Recipe { out: LANTERN as Item, count: 1, inputs: &[(IRON_INGOT, 1), (TORCH as Item, 1)] },
    Recipe { out: WOOD_HOE, count: 1, inputs: &[(PL, 2), (STICK, 2)] },
    Recipe { out: STONE_HOE, count: 1, inputs: &[(CB, 2), (STICK, 2)] },
    Recipe { out: IRON_HOE, count: 1, inputs: &[(IRON_INGOT, 2), (STICK, 2)] },
    Recipe { out: IRON_SHOVEL, count: 1, inputs: &[(IRON_INGOT, 1), (STICK, 2)] },
    Recipe { out: FURNACE as Item, count: 1, inputs: &[(CB, 8)] },
    Recipe { out: SHEARS, count: 1, inputs: &[(IRON_INGOT, 2)] },
    Recipe { out: SADDLE, count: 1, inputs: &[(LEATHER, 5), (IRON_INGOT, 1)] },
    Recipe { out: MAP, count: 1, inputs: &[(WHEAT_ITEM, 8), (COMPASS, 1)] },
    Recipe { out: COMPASS, count: 1, inputs: &[(IRON_INGOT, 4), (AETHER_SHARD, 1)] },
    Recipe { out: WOOL_BLOCK as Item, count: 1, inputs: &[(SILK, 4)] },
    Recipe { out: BED_HEAD as Item, count: 1, inputs: &[(PL, 3), (WOOL_BLOCK as Item, 3)] },
    Recipe { out: TORCH as Item, count: 8, inputs: &[(STICK, 2), (EMBER, 1)] },
    Recipe { out: BRICKS as Item, count: 1, inputs: &[(DIRT as Item, 2), (SAND as Item, 1), (COAL, 1)] },
    Recipe { out: SANDSTONE as Item, count: 1, inputs: &[(SAND as Item, 4)] },
    Recipe { out: MOSSY_STONE as Item, count: 1, inputs: &[(CB, 1), (TALL_GRASS as Item, 1)] },
    Recipe { out: GILDED as Item, count: 1, inputs: &[(GOLD_INGOT, 4)] },
    Recipe { out: STONE_BRICKS as Item, count: 4, inputs: &[(STONE as Item, 4)] },
    Recipe { out: STAIRS0 as Item, count: 4, inputs: &[(CB, 6)] },
    Recipe { out: (STAIRS0 + 4) as Item, count: 4, inputs: &[(STONE_BRICKS as Item, 6)] },
    Recipe { out: (STAIRS0 + 8) as Item, count: 4, inputs: &[(PL, 6)] },
    Recipe { out: (STAIRS0 + 12) as Item, count: 4, inputs: &[(DARK_PLANKS as Item, 6)] },
    Recipe { out: SLAB0 as Item, count: 6, inputs: &[(CB, 3)] },
    Recipe { out: (SLAB0 + 1) as Item, count: 6, inputs: &[(STONE_BRICKS as Item, 3)] },
    Recipe { out: (SLAB0 + 2) as Item, count: 6, inputs: &[(PL, 3)] },
    Recipe { out: (SLAB0 + 3) as Item, count: 6, inputs: &[(DARK_PLANKS as Item, 3)] },
    Recipe { out: WALL0 as Item, count: 6, inputs: &[(CB, 6)] },
    Recipe { out: (WALL0 + 2) as Item, count: 6, inputs: &[(STONE_BRICKS as Item, 6)] },
    Recipe { out: PAINTED0 as Item, count: 4, inputs: &[(PL, 4), (FLOWER_RED as Item, 1)] },
    Recipe { out: (PAINTED0 + 1) as Item, count: 4, inputs: &[(PL, 4), (CRYSTAL_SHARD as Item, 1)] },
    Recipe { out: (PAINTED0 + 2) as Item, count: 4, inputs: &[(PL, 4), (TALL_GRASS as Item, 1)] },
    Recipe { out: WOOL0 as Item, count: 1, inputs: &[(WOOL_BLOCK as Item, 1), (FLOWER_RED as Item, 1)] },
    Recipe { out: (WOOL0 + 1) as Item, count: 2, inputs: &[(WOOL0 as Item, 1), ((WOOL0 + 2) as Item, 1)] },
    Recipe { out: (WOOL0 + 2) as Item, count: 1, inputs: &[(WOOL_BLOCK as Item, 1), (FLOWER_YELLOW as Item, 1)] },
    Recipe { out: (WOOL0 + 3) as Item, count: 1, inputs: &[(WOOL_BLOCK as Item, 1), (TALL_GRASS as Item, 1)] },
    Recipe { out: (WOOL0 + 4) as Item, count: 1, inputs: &[(WOOL_BLOCK as Item, 1), (CRYSTAL_SHARD as Item, 1)] },
    Recipe { out: (WOOL0 + 5) as Item, count: 1, inputs: &[(WOOL_BLOCK as Item, 1), (AMETHYST as Item, 1)] },
    Recipe { out: (WOOL0 + 6) as Item, count: 1, inputs: &[(WOOL_BLOCK as Item, 1), (COAL, 1)] },
    Recipe { out: (WOOL0 + 7) as Item, count: 2, inputs: &[(WOOL_BLOCK as Item, 1), (WOOL0 as Item, 1)] },
    Recipe { out: ARMOR0, count: 1, inputs: &[(LEATHER, 5)] },
    Recipe { out: ARMOR0 + 1, count: 1, inputs: &[(LEATHER, 8)] },
    Recipe { out: ARMOR0 + 2, count: 1, inputs: &[(LEATHER, 7)] },
    Recipe { out: ARMOR0 + 3, count: 1, inputs: &[(LEATHER, 4)] },
    Recipe { out: ARMOR0 + 4, count: 1, inputs: &[(IRON_INGOT, 5)] },
    Recipe { out: ARMOR0 + 5, count: 1, inputs: &[(IRON_INGOT, 8)] },
    Recipe { out: ARMOR0 + 6, count: 1, inputs: &[(IRON_INGOT, 7)] },
    Recipe { out: ARMOR0 + 7, count: 1, inputs: &[(IRON_INGOT, 4)] },
    Recipe { out: ARMOR0 + 8, count: 1, inputs: &[(ZEPHYRITE, 5)] },
    Recipe { out: ARMOR0 + 9, count: 1, inputs: &[(ZEPHYRITE, 8)] },
    Recipe { out: ARMOR0 + 10, count: 1, inputs: &[(ZEPHYRITE, 7)] },
    Recipe { out: ARMOR0 + 11, count: 1, inputs: &[(ZEPHYRITE, 4)] },
    Recipe { out: SHIELD, count: 1, inputs: &[(PL, 6), (IRON_INGOT, 1)] },
    Recipe { out: BOW, count: 1, inputs: &[(STICK, 3), (SILK, 3)] },
    Recipe { out: ARROW, count: 4, inputs: &[(STICK, 1), (FEATHER, 1)] },
    Recipe { out: FISHING_ROD, count: 1, inputs: &[(STICK, 3), (SILK, 2)] },
    Recipe { out: FLINT_AND_STEEL, count: 1, inputs: &[(IRON_INGOT, 1), (GRAVEL as Item, 1)] },
    Recipe { out: BOAT, count: 1, inputs: &[(PL, 5)] },
    Recipe { out: PORTAL as Item, count: 1, inputs: &[(HEART_OF_MAGMA, 1), (AETHER_SHARD, 8), (OBSIDIAN as Item, 4)] },
];

// ------------------------------------------------------------------ furnace

/// what an item turns into in the furnace
pub fn smelt(i: Item) -> Option<Item> {
    Some(match i {
        x if x == IRON_ORE as Item => IRON_INGOT,
        x if x == GOLD_ORE as Item => GOLD_INGOT,
        x if x == SAND as Item => GLASS as Item,
        x if x == COBBLE as Item => STONE as Item,
        x if x == OAK_LOG as Item || x == BIRCH_LOG as Item || x == PINE_LOG as Item || x == AETHER_LOG as Item || x == DEAD_LOG as Item => COAL,
        RAW_BEEF => STEAK,
        RAW_PORK => COOKED_PORK,
        RAW_MUTTON => COOKED_MUTTON,
        RAW_CHICKEN => COOKED_CHICKEN,
        RAW_FISH => COOKED_FISH,
        x if x == SKY_ORE as Item => ZEPHYRITE,
        _ => return None,
    })
}

/// seconds of burning a fuel gives (one item smelts in 8 seconds)
pub fn fuel(i: Item) -> f32 {
    match i {
        COAL => 64.0,
        EMBER => 160.0,
        STICK => 4.0,
        x if x == PLANKS as Item || x == DARK_PLANKS as Item => 12.0,
        x if x == OAK_LOG as Item || x == BIRCH_LOG as Item || x == PINE_LOG as Item || x == DEAD_LOG as Item || x == CHARRED_LOG as Item || x == AETHER_LOG as Item => 12.0,
        x if x == HAY as Item => 20.0,
        x if x == SULFUR as Item => 48.0,
        x if tool(x).1 == 1 => 8.0, // wooden tools
        _ => 0.0,
    }
}
pub const SMELT_TIME: f32 = 8.0;

impl Recipe {
    pub fn can(&self, inv: &Inventory) -> bool {
        self.inputs.iter().all(|(i, n)| inv.count(*i) >= *n as u32)
    }
    /// craft once: true if it worked
    pub fn craft(&self, inv: &mut Inventory) -> bool {
        if !self.can(inv) {
            return false;
        }
        for (i, n) in self.inputs {
            inv.take(*i, *n as u32);
        }
        let left = inv.add(self.out, self.count);
        if left > 0 {
            // no room: give the ingredients back
            for (i, n) in self.inputs {
                inv.add(*i, *n);
            }
            inv.take(self.out, (self.count - left) as u32);
            return false;
        }
        true
    }
}

// ------------------------------------------------------------------ player state

pub struct Vitals {
    pub health: f32,
    pub air: f32,
    pub since_hurt: f32,
    pub hurt_flash: f32,
    pub dead: bool,
    pub fall_peak: f32,
    pub airborne: bool,
    pub tick: f32,
    /// seconds the player keeps burning after leaving the flames
    pub burn: f32,
}

impl Vitals {
    pub fn new() -> Vitals {
        Vitals { health: MAX_HEALTH, air: MAX_AIR, since_hurt: 99.0, hurt_flash: 0.0, dead: false, fall_peak: 0.0, airborne: false, tick: 0.0, burn: 0.0 }
    }
    /// returns true when this damage killed the player
    pub fn damage(&mut self, amount: f32) -> bool {
        if self.dead || amount <= 0.0 {
            return false;
        }
        self.health = (self.health - amount).max(0.0);
        self.since_hurt = 0.0;
        self.hurt_flash = 1.0;
        if self.health <= 0.0 {
            self.dead = true;
            return true;
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stone_needs_a_pickaxe() {
        assert!(drops(STONE, 0, 0.5).is_empty());
        assert_eq!(drops(STONE, WOOD_PICK, 0.5), vec![(COBBLE as Item, 1)]);
        assert!(drops(IRON_ORE, WOOD_PICK, 0.5).is_empty());
        assert_eq!(drops(IRON_ORE, STONE_PICK, 0.5), vec![(IRON_ORE as Item, 1)]);
        assert!(break_time(STONE, WOOD_PICK) < break_time(STONE, 0));
    }
    #[test]
    fn crafting_a_pickaxe() {
        let mut inv = Inventory::new();
        inv.add(OAK_LOG as Item, 2);
        let planks = RECIPES.iter().find(|r| r.out == PLANKS as Item).unwrap();
        assert!(planks.craft(&mut inv));
        assert!(planks.craft(&mut inv));
        let sticks = RECIPES.iter().find(|r| r.out == STICK).unwrap();
        assert!(sticks.craft(&mut inv));
        let pick = RECIPES.iter().find(|r| r.out == WOOD_PICK).unwrap();
        assert!(pick.craft(&mut inv));
        assert_eq!(inv.count(WOOD_PICK), 1);
        assert_eq!(inv.count(PLANKS as Item), 3);
    }
    #[test]
    fn stacking() {
        let mut inv = Inventory::new();
        assert_eq!(inv.add(DIRT as Item, 100), 0);
        assert_eq!(inv.count(DIRT as Item), 100);
        assert_eq!(inv.add(WOOD_PICK, 2), 0);
        assert_eq!(inv.slots.iter().flatten().filter(|s| s.item == WOOD_PICK).count(), 2);
        let txt = inv.to_text();
        let back = Inventory::from_text(&txt);
        assert_eq!(back.count(DIRT as Item), 100);
    }
}

/// what a click does to one slot and the stack held by the mouse: pick up, put down,
/// merge, swap; with the right button take half / put one
pub fn click_slot(here_slot: &mut Option<Stack>, cursor: &mut Option<Stack>, right: bool) {
    let cur = cursor.take();
    let here = here_slot.take();
    match (cur, here, right) {
        (None, Some(mut h), true) => {
            let half = h.count.div_ceil(2);
            let mut c = h;
            c.count = half;
            h.count -= half;
            *cursor = Some(c);
            *here_slot = if h.count > 0 { Some(h) } else { None };
        }
        (None, h, false) => *cursor = h,
        (None, None, true) => {}
        (Some(mut c), None, true) => {
            let mut one = c;
            one.count = 1;
            c.count -= 1;
            *here_slot = Some(one);
            *cursor = if c.count > 0 { Some(c) } else { None };
        }
        (Some(c), None, false) => *here_slot = Some(c),
        (Some(mut c), Some(mut h), r) if c.item == h.item && stack_max(c.item) > 1 => {
            let max = stack_max(c.item);
            let k = if r { 1.min(c.count) } else { c.count }.min(max - h.count);
            h.count += k;
            c.count -= k;
            *here_slot = Some(h);
            *cursor = if c.count > 0 { Some(c) } else { None };
        }
        (Some(c), Some(h), _) => {
            *here_slot = Some(c);
            *cursor = Some(h);
        }
    }
}

#[cfg(test)]
mod migrate_tests {
    use super::*;
    #[test]
    fn old_item_numbers_are_converted() {
        // an inventory saved by v0.30: a stick (200), iron sword (209), flint and steel (273), planks (10)
        let old = "0:200:5:0;1:209:1:100;2:273:1:60;3:10:32:0";
        let inv = Inventory::from_text(old);
        assert_eq!(inv.slots[0].unwrap().item, STICK);
        assert_eq!(inv.slots[1].unwrap().item, IRON_SWORD);
        assert_eq!(inv.slots[2].unwrap().item, FLINT_AND_STEEL);
        assert_eq!(inv.slots[3].unwrap().item, crate::blocks::PLANKS as Item);
        // saved again (v2) and read back: nothing moves twice, new blocks (200+) survive
        let mut inv2 = inv.clone();
        inv2.slots[4] = Some(Stack { item: crate::blocks::PALM_LOG as Item, count: 3, dur: 0 });
        let back = Inventory::from_text(&inv2.to_text());
        assert_eq!(back.slots[0].unwrap().item, STICK);
        assert_eq!(back.slots[4].unwrap().item, crate::blocks::PALM_LOG as Item);
        let c = crate::chests::from_text("0:221:3:0;1:120:4:0");
        assert_eq!(c[0].unwrap().item, IRON_INGOT);
        assert_eq!(c[1].unwrap().item, crate::blocks::ASH as Item);
    }
}
