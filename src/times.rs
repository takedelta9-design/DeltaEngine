// When things were in use: one table for everything that is put somewhere, on the shelves of shops and homes (stores.rs), as furniture (houses.rs), in yards
// (yards.rs) and along the streets (stands.rs). Whoever adds a thing gives it its years here; one without them makes a test fail.
//   - the years are those of ordinary people and streets, not of the invention
//   - nothing comes or goes in one year: `share` says how many of those who would have it have it that year
//   - what stands in its place before and after is `instead`
use std::collections::HashMap;
use std::sync::OnceLock;

pub const ANY: u16 = 0; // no year: a scene without a history, or a house of a saved game from before there was this table. Everything there is
const SPREAD: f32 = 25.0; // so many years after the first ones everybody has it who wants it
const FIRST: f32 = 0.15; // and so many of them in the first year

#[derive(Debug)]
pub struct Time {
    pub id: &'static str,
    pub from: u16, // 0: older than the first settlers
    pub rare: u16, // from here on fewer have it. NOW: it is as common as ever
    pub gone: u16, // and here the last one goes. KEPT: a few stay
    pub instead: &'static str,
    #[allow(dead_code)] // (for whoever reads this file, and the test asks that it is there)
    pub why: &'static str,
}
pub const NOW: u16 = u16::MAX;
pub const KEPT: u16 = u16::MAX;
const FEW: f32 = 0.12; // so many of those who had one keep it for good
const fn t(id: &'static str, from: u16, rare: u16, gone: u16, instead: &'static str, why: &'static str) -> Time {
    Time { id, from, rare, gone, instead, why }
}

impl Time {
    // how many of those who would have one have it in that year, 0..1
    pub fn share(&self, year: u16) -> f32 {
        if year == ANY {
            return 1.0;
        }
        let y = year as f32;
        let up = if self.from == 0 { 1.0 } else if year < self.from { 0.0 } else { FIRST + (1.0 - FIRST) * ((y - self.from as f32) / SPREAD).min(1.0) };
        let down = if self.rare == NOW || year <= self.rare {
            1.0
        } else if self.gone == KEPT {
            (1.0 - (y - self.rare as f32) / 50.0).max(FEW)
        } else {
            (1.0 - (y - self.rare as f32) / (self.gone - self.rare).max(1) as f32).max(0.0)
        };
        up * down
    }
}
// a thing by its id, or by the name one reads ("Tin of beans")
pub fn find(name: &str) -> Option<&'static Time> {
    static ALL: OnceLock<HashMap<&'static str, &'static Time>> = OnceLock::new();
    let all = ALL.get_or_init(|| TIMES.iter().map(|t| (t.id, t)).collect());
    all.get(name).copied().or_else(|| all.get(id(name).as_str()).copied())
}
pub fn id(name: &str) -> String {
    name.chars().filter(|c| *c != '\'').map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '_' }).collect()
}
// (what nobody gave its years is taken for a thing of our time, so that it does not turn up in an old house)
pub fn share(name: &str, year: u16) -> f32 {
    match find(name) {
        Some(t) => t.share(year),
        None => if year == ANY || year >= 1980 { 1.0 } else { 0.0 },
    }
}
// What somebody has who would have that thing: it, or what stands there before or after it. one: a number of theirs that stays the same from year to
// year, 0..1, so that they get it once and give it up once
pub fn of<'a>(name: &'a str, year: u16, one: f32) -> Option<&'a str> {
    if one < share(name, year) {
        return Some(name);
    }
    // (who has not got the new one yet keeps the old one as long as there are any, and who gave up the old one has the new one)
    std::iter::successors(find(name), |t| find(t.instead)).skip(1).take(3).map(|t| t.id).find(|n| share(n, year) > 0.0)
}

#[rustfmt::skip]
pub const TIMES: &[Time] = &[
    // ---- furniture (houses.rs). instead: "" nothing
    t("table", 0, NOW, KEPT, "", "always"),
    t("chair", 0, NOW, KEPT, "", "always"),
    t("stool", 0, NOW, KEPT, "", "always"),
    t("bench", 0, NOW, KEPT, "", "always"),
    t("shelf", 0, NOW, KEPT, "", "always"),
    t("chest", 0, 1920, KEPT, "drawers", "where clothes lay before there were wardrobes"),
    t("cupboard", 0, NOW, KEPT, "", "always"),
    t("drawers", 0, NOW, KEPT, "", "in good houses since about 1700"),
    t("bookcase", 1760, NOW, KEPT, "shelf", "books in ordinary homes: late 18th century"),
    t("armchair", 0, NOW, KEPT, "", "always, if a hard one at first"),
    t("sofa", 1800, NOW, KEPT, "bench", "in ordinary parlours from the 19th century"),
    t("wardrobe", 1790, NOW, KEPT, "chest", "took the place of the chest around 1800"),
    t("bed_single", 0, NOW, KEPT, "", "always"),
    t("bed_double", 0, NOW, KEPT, "", "always"),
    t("cradle", 0, 1930, KEPT, "", "cots took its place between the wars"),
    t("rug", 1780, NOW, KEPT, "", "woven by machine since the late 18th century; bare boards before"),
    t("picture_wall", 0, NOW, KEPT, "", "prints were cheap already"),
    t("clock_wall", 1800, NOW, KEPT, "", "cheap clocks from factories; unsure by some twenty years"),
    t("desk", 0, NOW, KEPT, "", "always"),
    t("school_desk", 1840, NOW, KEPT, "bench", "with the schools for everybody"),
    t("church_bench", 0, NOW, KEPT, "", "always"),
    t("washstand", 0, 1915, 1965, "sink", "until water came out of a wall"),
    t("sink", 1875, NOW, KEPT, "washstand", "water in the house: from the 1870s"),
    t("bath_tub", 1880, NOW, KEPT, "washstand", "a tub with a room of its own: from the 1880s"),
    t("toilet", 1880, NOW, KEPT, "bucket", "with the sewers: from the 1880s"),
    t("medicine_cabinet", 1885, NOW, KEPT, "", "with the bathroom"),
    t("stove", 1830, NOW, KEPT, "hearth", "iron ranges in ordinary kitchens from about 1840. Stays: the library has no cooker of today"),
    t("hearth", 0, 1840, 1900, "stove", "the open fire one cooked on (made of parts: homely.rs)"),
    t("fridge", 1935, NOW, KEPT, "", "in every second kitchen by 1950"),
    t("kitchen_counter", 1925, NOW, KEPT, "table", "fitted kitchens"),
    t("lamp_table", 0, NOW, KEPT, "", "oil, then gas, then electric: one shape for all"),
    t("candle", 0, 1905, KEPT, "", "until there was electric light"),
    t("counter", 0, NOW, KEPT, "", "always"),
    t("shop_shelf", 0, NOW, KEPT, "", "always"),
    t("barrel", 0, 1935, KEPT, "crate_box", "until drums, tins and cartons"),
    t("crate_box", 0, NOW, KEPT, "", "boxes of boards; the library has no carton"),
    t("workbench", 0, NOW, KEPT, "", "always"),
    t("anvil", 0, 1930, KEPT, "workbench", "until the smith became a mechanic"),
    t("hospital_bed", 1850, NOW, KEPT, "bed_single", "iron beds in wards"),
    t("hay_bale", 1890, NOW, KEPT, "", "presses with string; loose hay before, which the library does not have"),
    t("broom", 0, NOW, KEPT, "", "always"),
    t("bucket", 0, NOW, KEPT, "", "always"),
    t("house_door", 0, NOW, KEPT, "", "always"),
    // ---- food
    t("wheat", 0, NOW, KEPT, "", "always"), t("barley", 0, NOW, KEPT, "", "always"), t("oats", 0, NOW, KEPT, "", "always"), t("maize", 0, NOW, KEPT, "", "always"),
    t("beans", 0, NOW, KEPT, "", "always"), t("potatoes", 1750, NOW, KEPT, "", "a common field crop from the middle of the 18th century"), t("cabbage", 0, NOW, KEPT, "", "always"),
    t("onions", 0, NOW, KEPT, "", "always"), t("carrots", 0, NOW, KEPT, "", "always"), t("turnips", 0, NOW, KEPT, "", "always"), t("apples", 0, NOW, KEPT, "", "always"),
    t("grapes", 0, NOW, KEPT, "", "always"), t("olives", 0, NOW, KEPT, "", "always"), t("wild_fruit", 0, NOW, KEPT, "", "always"), t("berries", 0, NOW, KEPT, "", "always"),
    t("nuts", 0, NOW, KEPT, "", "always"), t("mushrooms", 0, NOW, KEPT, "", "always"), t("honey", 0, NOW, KEPT, "", "always"), t("honey_jar", 0, NOW, KEPT, "", "always"),
    t("meat", 0, NOW, KEPT, "", "always"), t("game", 0, NOW, KEPT, "", "always"), t("poultry", 0, NOW, KEPT, "", "always"), t("fish", 0, NOW, KEPT, "", "always"),
    t("shellfish", 0, NOW, KEPT, "", "always"), t("eggs", 0, NOW, KEPT, "", "always"), t("milk", 0, NOW, KEPT, "", "always"), t("butter", 0, NOW, KEPT, "", "always"),
    t("cheese", 0, NOW, KEPT, "", "always"), t("flour", 0, NOW, KEPT, "", "always"), t("bread", 0, NOW, KEPT, "", "always"), t("sausages", 0, NOW, KEPT, "", "always"),
    t("smoked_meat", 0, NOW, KEPT, "", "always"), t("dried_meat", 0, NOW, KEPT, "", "always"), t("salted_fish", 0, 1950, KEPT, "", "until there was ice and tin"),
    t("jam", 0, NOW, KEPT, "", "always"), t("jar_of_jam", 0, NOW, KEPT, "", "always, in earthenware at first"), t("sugar", 1760, NOW, KEPT, "", "cheap enough for all from the later 18th century"),
    t("cooking_oil", 0, NOW, KEPT, "", "always"), t("cooked_meal", 0, NOW, KEPT, "", "always"), t("beer", 0, NOW, KEPT, "", "always"), t("wine", 0, NOW, KEPT, "", "always"),
    t("spirits", 0, NOW, KEPT, "", "always"), t("wine_bottle", 0, NOW, KEPT, "", "glass bottles with corks since the 17th century"),
    t("beer_bottle", 1840, NOW, KEPT, "", "out of the barrel before"),
    t("milk_bottle", 1900, 1975, KEPT, "", "glass bottles at the door; out of the can before, cartons after. The library has neither"),
    t("water_bottle", 1980, NOW, KEPT, "", "bottles of plastic: 1973, everywhere in the 1980s"),
    t("tin_of_beans", 1870, NOW, KEPT, "", "tins from factories; common in shops from about 1870"), t("tin_of_meat", 1870, NOW, KEPT, "", "as above"),
    t("tin_of_fish", 1870, NOW, KEPT, "", "as above"), t("tin_of_fruit", 1875, NOW, KEPT, "", "as above, a little later"),
    t("animal_feed", 1860, NOW, KEPT, "", "ready mixed, in sacks"), t("pet_food", 1930, NOW, KEPT, "", "dog biscuits earlier, tins between the wars"),
    // ---- in the house
    t("cup", 0, NOW, KEPT, "", "always"), t("plate", 0, NOW, KEPT, "", "always"), t("plate_and_cup", 0, NOW, KEPT, "", "always"), t("cooking_pot", 0, NOW, KEPT, "", "always"),
    t("frying_pan", 0, NOW, KEPT, "", "always"), t("jar", 0, NOW, KEPT, "", "always, in earthenware at first"), t("glass_bottle", 0, NOW, KEPT, "", "always"),
    t("towel", 0, NOW, KEPT, "", "always"), t("soap", 0, NOW, KEPT, "", "always"), t("blanket", 0, NOW, KEPT, "", "always"), t("pillow", 0, NOW, KEPT, "", "always"),
    t("bed", 0, NOW, KEPT, "", "always"), t("basket", 0, NOW, KEPT, "", "always"), t("cane_chair", 0, NOW, KEPT, "", "always"), t("sack", 0, 1965, KEPT, "", "paper and plastic after the war"),
    t("mat", 0, NOW, KEPT, "", "always"), t("comb", 0, NOW, KEPT, "", "always"), t("toy", 0, NOW, KEPT, "", "always"), t("ring", 0, NOW, KEPT, "", "always"), t("coins", 0, NOW, KEPT, "", "always"),
    t("clock", 0, NOW, KEPT, "", "in good houses"), t("crate", 0, NOW, KEPT, "", "always"),
    t("candle_box", 0, 1905, 1975, "", "until there was electric light; single candles are still sold"), t("tallow_candle", 0, 1850, 1910, "", "until stearin and paraffin"),
    t("matches", 1835, 1985, KEPT, "", "friction matches: 1830s; lighters after"),
    t("lantern", 0, 1915, 1965, "", "until every hand had a torch"),
    t("light_bulb", 1905, NOW, KEPT, "", "with the current"), t("battery", 1912, NOW, KEPT, "", "with the torch"),
    t("torch", 1915, NOW, KEPT, "", "in every shop for tools after the first war"),
    t("radio", 1926, 2000, KEPT, "", "with the first stations"), t("television", 1953, NOW, KEPT, "", "in ordinary homes"), t("telephone", 1905, 2010, KEPT, "", "in shops first; homes from the 1920s"),
    t("washing_machine", 1950, NOW, KEPT, "", "in ordinary homes"), t("sewing_machine", 1862, 1975, KEPT, "", "bought on instalments from the 1860s"),
    t("book", 0, NOW, KEPT, "", "always"), t("newspaper", 1760, 2005, KEPT, "", "in every port town by then"), t("map_folded", 1780, 2008, KEPT, "", "printed for travellers; telephones after"),
    t("photograph", 1862, NOW, KEPT, "", "small ones on card for everybody"),
    // ---- tools
    t("knife", 0, NOW, KEPT, "", "always"), t("hand_axe", 0, NOW, KEPT, "", "always"), t("felling_axe", 0, NOW, KEPT, "", "always"), t("saw", 0, NOW, KEPT, "", "always"),
    t("hammer", 0, NOW, KEPT, "", "always"), t("pickaxe", 0, NOW, KEPT, "", "always"), t("shovel", 0, NOW, KEPT, "", "always"), t("hoe", 0, NOW, KEPT, "", "always"),
    t("scythe", 0, 1930, KEPT, "", "until the mowers"), t("pitchfork", 0, 1960, KEPT, "", "until the balers"), t("plough", 0, NOW, KEPT, "", "always"),
    t("crowbar", 0, NOW, KEPT, "", "always"), t("wrench", 1820, NOW, KEPT, "", "with the machines"), t("screwdriver", 1800, NOW, KEPT, "", "with cut screws"),
    t("toolbox", 1890, NOW, KEPT, "", "of sheet metal; of boards before"), t("needle_and_thread", 0, NOW, KEPT, "", "always"), t("fishing_rod", 0, NOW, KEPT, "", "always"),
    t("fishing_net", 0, NOW, KEPT, "", "always"), t("snare", 0, 1950, KEPT, "", "forbidden in most places since"), t("chainsaw", 1955, NOW, KEPT, "", "light enough for one"),
    t("generator", 1935, NOW, KEPT, "", "small enough to carry"),
    // ---- weapons
    t("club", 0, NOW, KEPT, "", "always"), t("sharpened_stick", 0, NOW, KEPT, "", "always"), t("spear", 0, 1750, 1850, "", "out of use early"), t("hunting_knife", 0, NOW, KEPT, "", "always"),
    t("machete", 1800, NOW, KEPT, "", "from overseas"), t("sword", 0, 1800, 1900, "", "until uniforms were all that was left of it"), t("baseball_bat", 1885, NOW, KEPT, "", "with the game"),
    t("nailed_bat", 1885, NOW, KEPT, "", "with the bat"), t("bow", 0, 1750, KEPT, "", "for sport only"), t("crossbow", 0, 1750, KEPT, "", "for sport only"), t("arrow", 0, 1750, KEPT, "", "with the bow"),
    t("bolt", 0, 1750, KEPT, "", "with the crossbow"), t("musket", 0, 1845, 1885, "", "until cartridges"), t("powder_and_ball", 0, 1845, 1885, "", "with the musket"),
    t("shotgun", 1860, NOW, KEPT, "", "loaded from behind"), t("hunting_rifle", 1868, NOW, KEPT, "", "with cartridges"), t("pistol", 1855, NOW, KEPT, "", "revolvers from factories"),
    t("shotgun_shell", 1860, NOW, KEPT, "", "with the gun"), t("rifle_round", 1868, NOW, KEPT, "", "with the rifle"), t("pistol_round", 1862, NOW, KEPT, "", "with the pistol"),
    // ---- clothes and bags
    t("shirt", 0, NOW, KEPT, "", "always"), t("trousers", 1790, NOW, KEPT, "", "breeches before"), t("dress", 0, NOW, KEPT, "", "always"), t("socks", 0, NOW, KEPT, "", "always"),
    t("underwear", 0, NOW, KEPT, "", "always"), t("pullover", 1850, NOW, KEPT, "", "fishermen first"), t("coat", 0, NOW, KEPT, "", "always"), t("fur_coat", 0, 1985, KEPT, "", "out of favour since"),
    t("leather_jacket", 1920, NOW, KEPT, "", "drivers and pilots first"), t("raincoat", 1840, NOW, KEPT, "", "cloth with rubber: 1820s"), t("work_clothes", 0, NOW, KEPT, "", "always"),
    t("uniform", 0, NOW, KEPT, "", "always"), t("hat", 0, 1960, KEPT, "", "nobody went out without one until the 1960s"), t("gloves", 0, NOW, KEPT, "", "always"),
    t("shoes", 0, NOW, KEPT, "", "always"), t("boots", 0, NOW, KEPT, "", "always"), t("sling", 0, NOW, KEPT, "", "a cloth tied round the shoulder"),
    t("backpack", 1880, NOW, KEPT, "", "for walkers; soldiers' knapsacks before"), t("duffle", 1900, NOW, KEPT, "", "with the soldiers and sailors; unsure"),
    // ---- medicine
    t("bandage", 0, NOW, KEPT, "", "always"), t("herbal_remedy", 0, 1930, KEPT, "", "until pills"), t("herbal_tea", 0, NOW, KEPT, "", "always"), t("splint", 0, NOW, KEPT, "", "always"),
    t("painkillers", 1900, NOW, KEPT, "", "tablets: 1900"), t("disinfectant", 1868, NOW, KEPT, "", "carbolic"), t("antibiotics", 1946, NOW, KEPT, "", "after the second war"),
    t("vaccine", 1890, NOW, KEPT, "", "kept by doctors"), t("doctors_bag", 1820, 1965, 2005, "", "while doctors came to the house"),
    // ---- what others are made of
    t("log", 0, NOW, KEPT, "", "always"), t("branches", 0, NOW, KEPT, "", "always"), t("bark", 0, NOW, KEPT, "", "always"), t("resin", 0, NOW, KEPT, "", "always"), t("cork", 0, NOW, KEPT, "", "always"),
    t("wicker", 0, NOW, KEPT, "", "always"), t("cane", 0, NOW, KEPT, "", "always"), t("reeds", 0, NOW, KEPT, "", "always"), t("stone", 0, NOW, KEPT, "", "always"), t("clay", 0, NOW, KEPT, "", "always"),
    t("sand", 0, NOW, KEPT, "", "always"), t("iron_ore", 0, NOW, KEPT, "", "always"), t("copper_ore", 0, NOW, KEPT, "", "always"), t("lead_ore", 0, NOW, KEPT, "", "always"),
    t("minerals", 0, NOW, KEPT, "", "always"), t("coal", 0, 1960, KEPT, "", "until oil and gas"), t("salt", 0, NOW, KEPT, "", "always"), t("water", 0, NOW, KEPT, "", "always"),
    t("herbs", 0, NOW, KEPT, "", "always"), t("hay", 0, NOW, KEPT, "", "always"), t("straw", 0, NOW, KEPT, "", "always"), t("flax", 0, NOW, KEPT, "", "always"), t("cotton", 0, NOW, KEPT, "", "always"),
    t("fibre", 0, NOW, KEPT, "", "always"), t("wool", 0, NOW, KEPT, "", "always"), t("stuffing", 0, NOW, KEPT, "", "always"), t("hops", 0, NOW, KEPT, "", "always"),
    t("sugar_beet", 1830, NOW, KEPT, "", "the first works"), t("hide", 0, NOW, KEPT, "", "always"), t("pelt", 0, NOW, KEPT, "", "always"), t("fat", 0, NOW, KEPT, "", "always"), t("bone", 0, NOW, KEPT, "", "always"),
    t("horn", 0, NOW, KEPT, "", "always"), t("gut", 0, NOW, KEPT, "", "always"), t("feathers", 0, NOW, KEPT, "", "always"), t("beeswax", 0, NOW, KEPT, "", "always"), t("manure", 0, NOW, KEPT, "", "always"),
    t("carcass", 0, NOW, KEPT, "", "always"), t("charcoal", 0, 1900, KEPT, "", "until coke and coal were everywhere"), t("boards", 0, NOW, KEPT, "", "always"), t("iron", 0, NOW, KEPT, "", "always"),
    t("steel", 1860, NOW, KEPT, "", "cheap since the converters"), t("copper", 0, NOW, KEPT, "", "always"), t("lead", 0, 1970, KEPT, "", "known to be poison"), t("nails", 0, NOW, KEPT, "", "always"),
    t("wire", 0, NOW, KEPT, "", "always"), t("sheet_metal", 1820, NOW, KEPT, "", "rolled"), t("machine_parts", 1820, NOW, KEPT, "", "with the machines"), t("electric_parts", 1895, NOW, KEPT, "", "with the current"),
    t("lime", 0, NOW, KEPT, "", "always"), t("brick", 0, NOW, KEPT, "", "always"), t("roof_tile", 0, NOW, KEPT, "", "always"), t("cement", 1850, NOW, KEPT, "", "in sacks from the works"),
    t("window_glass", 0, NOW, KEPT, "", "always"), t("leather", 0, NOW, KEPT, "", "always"), t("yarn", 0, NOW, KEPT, "", "always"), t("cloth", 0, NOW, KEPT, "", "always"), t("rope", 0, NOW, KEPT, "", "always"),
    t("glue", 0, NOW, KEPT, "", "always"), t("paper", 0, NOW, KEPT, "", "always"), t("paint", 0, NOW, KEPT, "", "always"), t("chemicals", 1830, NOW, KEPT, "", "with the first works"),
    t("plastic", 1950, NOW, KEPT, "", "in everything after the war"), t("rubber", 1845, NOW, KEPT, "", "since it is cured"), t("powder", 0, 1890, KEPT, "", "until smokeless"), t("fuel", 1905, NOW, KEPT, "", "with the cars"),
    t("ash", 0, NOW, KEPT, "", "always"), t("rags", 0, NOW, KEPT, "", "always"), t("scrap_metal", 0, NOW, KEPT, "", "always"), t("broken_glass", 0, NOW, KEPT, "", "always"), t("old_wood", 0, NOW, KEPT, "", "always"),
    t("rubble", 0, NOW, KEPT, "", "always"), t("rubbish", 0, NOW, KEPT, "", "always"),
    // ---- the library has these under names of their own
    t("arrow_bundle", 0, 1750, KEPT, "", "with the bow"), t("axe_handle", 0, NOW, KEPT, "", "always"), t("ball", 0, NOW, KEPT, "", "always"), t("cartridges_box", 1862, NOW, KEPT, "", "with the pistol"),
    t("doll", 0, NOW, KEPT, "", "always"), t("flour_sack", 0, 1965, KEPT, "", "paper bags after the war"), t("guitar", 1790, NOW, KEPT, "", "with six strings"),
    t("iodine_bottle", 1845, 1990, KEPT, "", "painted on every wound for a hundred years"), t("kettle", 0, NOW, KEPT, "", "always"), t("key", 0, NOW, KEPT, "", "always"), t("kitchen_knife", 0, NOW, KEPT, "", "always"),
    t("log_split", 0, NOW, KEPT, "", "always"), t("nails_box", 1800, NOW, KEPT, "", "cut by machine, sold by the box"), t("oil_can", 1850, NOW, KEPT, "", "with the machines"), t("pencil", 1760, NOW, KEPT, "", "from factories"),
    t("petrol_can", 1903, NOW, KEPT, "", "with the cars"), t("pills_bottle", 1870, NOW, KEPT, "", "pills in small bottles from factories"), t("plank", 0, NOW, KEPT, "", "always"), t("pliers", 0, NOW, KEPT, "", "always"),
    t("revolver", 1855, NOW, KEPT, "", "from factories"), t("salt_tin", 1900, NOW, KEPT, "", "out of the sack before"), t("scarf", 0, NOW, KEPT, "", "always"), t("scissors", 0, NOW, KEPT, "", "always"),
    t("sickle", 0, 1930, KEPT, "", "until the mowers"), t("spade", 0, NOW, KEPT, "", "always"), t("sugar_bag", 1860, NOW, KEPT, "", "in paper bags; off the loaf before"), t("tea_tin", 1840, NOW, KEPT, "", "since tea was cheap enough for all"),
    // ---- on the road and on the water
    t("handcart", 0, 1930, KEPT, "", "until the vans"), t("wagon", 0, 1915, 1960, "", "until the lorries"), t("saddle", 0, 1920, KEPT, "", "for sport since"), t("rowing_boat", 0, NOW, KEPT, "", "always"),
    t("sailing_boat", 0, 1910, KEPT, "", "for sport since"), t("motor_boat", 1910, NOW, KEPT, "", "with the engines"), t("bicycle", 1888, NOW, KEPT, "", "with two wheels alike and air in the tyres"),
    t("car", 1905, NOW, KEPT, "", "seen every day by then"), t("truck", 1912, NOW, KEPT, "", "with the first war"), t("tractor", 1920, NOW, KEPT, "", "after the first war"),
    // ---- along the streets (stands.rs; made by code)
    t("oil_lamp", 1740, 1825, 1885, "", "a few at corners"), t("gas_lamp", 1816, 1905, 1996, "", "first towns: 1810s"), t("arc_lamp", 1894, 1950, 1996, "", "electric light on a curved arm"),
    t("street_lamp", 1950, NOW, KEPT, "", "on tall steel posts"), t("street_name", 1840, NOW, KEPT, "", "with the numbers of the houses"), t("litter_bin", 1920, NOW, KEPT, "", "between the wars"),
    t("street_tree", 1845, NOW, KEPT, "", "planted along the new avenues"), t("floodlight", 1950, NOW, KEPT, "", "round the playing fields"),
    t("street_bench", 1855, NOW, KEPT, "", "with the first public walks"), t("tree_grate", 1885, NOW, KEPT, "", "of cast iron"), t("bicycle_stand", 1970, NOW, KEPT, "", "of bent tube"),
    t("bus_shelter", 1955, NOW, KEPT, "", "of glass and steel, with a poster"), t("parking_meter", 1956, NOW, KEPT, "", "first in the 1950s; by telephone today"),
    t("hydrant", 1902, NOW, KEPT, "", "a post over the ground. In the older mains it lay under a lid"), t("cabinet", 1930, NOW, KEPT, "", "for telephone and current"),
    t("bollard", 1935, NOW, KEPT, "", "of steel, against cars. Corner stones before are not made yet"),
    t("street_pump", 0, 1880, 1915, "", "until water came into the houses"), t("horse_trough", 0, 1910, 1940, "", "as long as horses"), t("hitching_post", 0, 1905, 1935, "", "as long as horses"),
    t("traffic_light", worldsim::laid::LIGHTS, NOW, KEPT, "", "laid.rs says when, for the crossings go by it"), t("tree", 0, NOW, KEPT, "", "where there is earth"), t("quay_railing", 0, NOW, KEPT, "", "always"),
    // ---- on and before the buildings (facades.rs; made by code)
    t("column", 0, NOW, KEPT, "", "always"), t("roof_tank", 1880, 1960, KEPT, "", "with the first houses higher than the water rises"), t("roof_cooler", 1955, NOW, KEPT, "", "cooled air in offices"),
    t("roof_vent", 1890, NOW, KEPT, "", "with drains inside the house"), t("satellite_dish", 1987, NOW, KEPT, "", "small ones for homes"), t("roof_mast", 1948, NOW, KEPT, "", "for television"),
    t("works_stack", 0, NOW, KEPT, "", "as old as the works it stands on"),
    t("goods_at_the_door", 0, 1900, 1935, "", "barrels and crates before the shops"),
    // ---- in yards (yards.rs, stands.rs; made by code)
    t("well", 0, 1890, KEPT, "", "until the water main came by; a few stay for their looks"), t("woodpile", 0, 1930, KEPT, "", "until coal, oil and gas"), t("shed", 0, 1950, KEPT, "", "for coal, wood and hens; later some gardens have one"),
    t("washing_line", 0, NOW, KEPT, "", "always; driers have not ended it"), t("rain_barrel", 0, 1930, KEPT, "", "of wood"), t("haystack", 0, 1940, 1985, "", "until the balers"),
    t("cart", 0, 1915, 1960, "", "until lorries and tractors"), t("yard_lamp", 0, 1920, 1960, "", "a lantern on a post"),
];

#[cfg(test)]
mod tests {
    use super::*;
    // every name there is in the repository has its years: the furniture and goods that code asks for by name, those that can be carried without a model, and the
    // list of all things of the living world. And the whole catalogue, where it is
    #[test]
    fn everything_has_its_years() {
        let mut names: Vec<String> = crate::things::all().iter().map(|m| m.id.clone()).collect();
        if !std::path::Path::new("library/things/things.txt").exists() {
            println!("SKIPPED the catalogue itself: no library/things. Asked instead: the names in the code and in docs/LIVING_WORLD.md");
        }
        names.extend(crate::creator::goods::START.iter().map(|s| s.0.to_string()));
        names.extend(crate::creator::stores::named().map(String::from));
        names.extend(crate::houses::NAMED.iter().map(|s| s.to_string()));
        for file in [include_str!("stands.rs"), include_str!("yards.rs")] {
            names.extend(["share(\"", "here(\"", "has(\"", "from(\"", "times::find(\""].iter().flat_map(|call| file.split(call).skip(1)).filter_map(|r| Some(r.split_once('"')?.0.to_string())));
        }
        let list = std::fs::read_to_string("docs/LIVING_WORLD.md").unwrap();
        let of_things = &list[list.find("\n## Things").unwrap()..list.find("\n## How materials").unwrap()];
        let items: Vec<String> = of_things.lines().filter(|l| l.starts_with("| ") && !l.starts_with("| item")).map(|l| l.split('|').nth(1).unwrap().trim().to_string()).collect();
        assert!(items.len() > 200, "{} things in the list", items.len());
        names.extend(items);
        names.retain(|n| find(n).is_none());
        names.sort();
        names.dedup();
        println!("RESULT things without a year: {}", if names.is_empty() { "none".into() } else { names.join(", ") });
        assert!(names.is_empty(), "no years in times.rs for: {}", names.join(", "));
    }
    // Houses of all trades and shops of all signs, in eight years: nothing stands or lies there that is too new or long gone, and no room is left empty for that. Counted
    // against the same houses without a year, in which there is everything
    #[test]
    fn everything_fits_its_year() {
        use crate::creator::stores;
        use crate::facades::Wares::*;
        use crate::houses::{self, Use};
        let all = crate::things::all();
        let years = [ANY, 1750, 1800, 1850, 1890, 1920, 1950, 1980, 2026];
        let uses = [Use::Kitchen, Use::Living, Use::Bed, Use::Bath, Use::Store, Use::Shop, Use::Bar, Use::Office, Use::School, Use::Ward, Use::Work, Use::Barn, Use::Study];
        let mut bare = vec![];
        for year in years {
            // (of each sort of room: how many, how many without furniture, how many of those that hold things hold none, how many things)
            let mut n = vec![[0usize; 4]; uses.len()];
            let (mut trades, mut cooks) = (std::collections::HashSet::new(), [0usize; 2]);
            for k in 0..900 {
                let i = houses::tests::some(k);
                trades.insert(i.trade);
                let p = houses::plan_for(&i, &|_, _| -0.6, 1 + k % 2, year);
                let has = stores::stock(&i, &p);
                let fits = |m: &crate::things::Model, what: &str| {
                    let t = m.time.unwrap_or_else(|| panic!("{} has no years", m.id));
                    assert!(t.share(year) > 0.0, "house {k} in {year}: {} {what}, which is of {} to {}", m.id, t.from, t.gone);
                };
                p.puts.iter().for_each(|q| fits(&all[q.what as usize], "stands there"));
                has.iter().flat_map(|h| h.within.iter().copied().chain(h.upon.iter().map(|u| u.0))).for_each(|w| fits(&all[w], "lies there"));
                for (r, room) in p.rooms.iter().enumerate() {
                    let Some(u) = uses.iter().position(|u| *u == room.what) else { continue };
                    let here: Vec<_> = has.iter().filter(|h| p.puts[h.put].room as usize == r).collect();
                    let things: usize = here.iter().map(|h| h.within.len() + h.upon.len()).sum();
                    let hot = p.hearths.iter().any(|h| h.1 as usize == r);
                    n[u][0] += 1;
                    n[u][1] += (!hot && !p.puts.iter().any(|q| q.room as usize == r)) as usize;
                    n[u][2] += (!here.is_empty() && things == 0) as usize;
                    n[u][3] += things;
                    if room.what == Use::Kitchen {
                        cooks[0] += 1;
                        cooks[1] += (hot || p.puts.iter().any(|q| q.room as usize == r && all[q.what as usize].id == "stove")) as usize;
                    }
                }
            }
            println!("RESULT {year}: {} trades, {} of {} kitchens with a fire; {}", trades.len(), cooks[1], cooks[0], uses.iter().zip(&n).map(|(u, n)| format!("{u:?} {} (bare {}, nothing in them {}, things {})", n[0], n[1], n[2], n[3])).collect::<Vec<_>>().join(", "));
            for (u, n) in n.iter().enumerate() {
                assert!(n[0] > 0, "no {:?} among the houses", uses[u]);
            }
            bare.push((n, cooks));
        }
        let (first, cooked) = &bare[0];
        for (year, (n, cooks)) in years.iter().zip(&bare).skip(1) {
            assert!(cooks[1] * 100 >= cooked[1] * 95, "{year}: {} of {} kitchens have a fire, without a year {}", cooks[1], cooks[0], cooked[1]);
            for (u, (n, was)) in n.iter().zip(first).enumerate() {
                assert!(n[1] <= was[1] + n[0] / 50 && n[2] <= was[2] + n[0] / 10, "{year}: of {} {:?} {} are bare and {} have nothing in them; without a year {} and {}", n[0], uses[u], n[1], n[2], was[1], was[2]);
            }
        }
        // the shops: always at least two things for every sign, and one of them common. (The streets: a test in stands.rs)
        for year in years {
            for w in [Bread, Meat, Dairy, Food, Cloth, Cure, Tools, Light, Drink, Papers, News, Mixed, Table, Desk] {
                let l: Vec<f32> = all.iter().filter(|m| !m.furniture() && stores::sells(w, m)).map(|m| m.share(year)).filter(|s| *s > 0.0).collect();
                let sign = year == ANY || w == Light || crate::facades::SIGNS.iter().any(|s| s.0 == crate::facades::SHOP && (s.2..s.3).contains(&year) && s.4 == Some(w));
                // (no news, tobacco or banks in the oldest towns: nobody has such a shop there)
                assert!(sign || matches!(w, News | Desk) && year < 1830, "{year}: no shop has a sign for {w:?}");
                if !sign {
                    continue;
                }
                // (a bookseller has books, of which the library has one)
                assert!(l.len() >= if w == Papers { 1 } else { 2 } && l.iter().any(|s| *s >= 0.5), "{year}: {w:?} has {} things to sell", l.len());
            }
        }
    }
    #[test]
    fn the_table_is_sound() {
        let mut had = std::collections::HashSet::new();
        for t in TIMES {
            assert!(had.insert(t.id) && t.id == id(t.id) && !t.why.is_empty(), "{t:?}");
            assert!(t.from <= t.rare && t.rare <= t.gone && (t.instead.is_empty() || find(t.instead).is_some()), "{t:?}");
            assert!(t.share(ANY) == 1.0 && (t.from == 0 || t.share(t.from - 1) == 0.0) && (t.gone == KEPT || t.share(t.gone) == 0.0), "{t:?}");
            // nothing comes or goes from one year to the next
            let jump = (1727..2100).map(|y| (t.share(y + 1) - t.share(y)).abs()).fold(0.0, f32::max);
            assert!(jump <= 0.151, "{} jumps by {jump}", t.id);
        }
        // the same people have a thing until they give it up, and what was before it before
        assert_eq!([1800, 1890, 2026].map(|y| of("stove", y, 0.5)), [Some("hearth"), Some("stove"), Some("stove")]);
        assert_eq!([1800, 1890, 2026].map(|y| of("washstand", y, 0.5)), [Some("washstand"), Some("washstand"), Some("sink")]);
        assert_eq!([1750, 1890, 1950, 2026].map(|y| of("water_bottle", y, 0.1)), [None, None, None, Some("water_bottle")]);
    }
}
