//! Official World Coffee Research (WCR) Sensory Lexicon v2.0 entries.
//! Source: https://worldcoffeeresearch.org/resources/sensory-lexicon
//! Extracted from `20250917-WCR-Sensory-Lexicon-2-0.pdf` (WCR & Kansas State University).

/// A single calibrated physical reference row from the WCR Sensory Lexicon.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LexiconReference {
    pub reference: &'static str,
    pub intensity: &'static str,
    pub preparation: &'static str,
}

/// A descriptor entry from the official WCR Sensory Lexicon v2.0.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LexiconEntry {
    pub key: &'static str,
    pub display_en: &'static str,
    pub display_ko: &'static str,
    pub definition: &'static str,
    pub references: &'static [LexiconReference],
}

pub const LEXICON_SOURCE_URL: &str = "https://worldcoffeeresearch.org/resources/sensory-lexicon";

pub const LEXICON_ENTRIES: &[LexiconEntry] = &[
    LexiconEntry {
        key: "acetic acid",
        display_en: "Acetic Acid",
        display_ko: "아세트산",
        definition: "A sour, astringent, slightly pungent aromatic associated with vinegar.",
        references: &[
            LexiconReference {
                reference: "0.5% acetic acid solution",
                intensity: "Aroma: 2.0",
                preparation: "Serve in a 1-ounce cup. Cover with a plastic lid.",
            },
            LexiconReference {
                reference: "0.5% acetic acid solution",
                intensity: "Flavor: 2.0",
                preparation: "Serve in a 1-ounce cup. Cover with a plastic lid.",
            },
            LexiconReference {
                reference: "1.0% acetic acid solution",
                intensity: "Aroma: 2.5",
                preparation: "Serve in a 1-ounce cup. Cover with a plastic lid.",
            },
            LexiconReference {
                reference: "1.0% acetic acid solution",
                intensity: "Flavor: 3.0",
                preparation: "Serve in a 1-ounce cup. Cover with a plastic lid.",
            },
            LexiconReference {
                reference: "2.0% acetic acid solution",
                intensity: "Aroma: 3.0",
                preparation: "Serve in a 1-ounce cup. Cover with a plastic lid.",
            },
            LexiconReference {
                reference: "2.0% acetic acid solution",
                intensity: "Flavor: 4.5",
                preparation: "Serve in a 1-ounce cup. Cover with a plastic lid.",
            },
            LexiconReference {
                reference: "FlavorActiV \"acetic\" (acetic acid)",
                intensity: "*",
                preparation: "Prepare according to FlavorActiV package instructions.",
            },
        ],
    },
    LexiconEntry {
        key: "acrid",
        display_en: "Acrid",
        display_ko: "매캐한",
        definition: "The sharp, pungent, bitter, acidic aromatic associated with products that are excessively roasted or browned.",
        references: &[
            LexiconReference {
                reference: "Alf's Natural Nutrition Red Wheat Cereal",
                intensity: "Aroma: 3.0",
                preparation: "Serve 2 tablespoons cereal in a medium snifter. Cover.",
            },
            LexiconReference {
                reference: "Alf's Natural Nutrition Red Wheat Cereal",
                intensity: "Flavor: 3.0",
                preparation: "Serve 1 tablespoon cereal in a 1-ounce cup. Cover with a plastic lid.",
            },
            LexiconReference {
                reference: "Wright's Liquid Smoke Mesquite",
                intensity: "Aroma: 9.5",
                preparation: "Place 1 drop of liquid smoke on a cotton ball in a large snifter. Cover.",
            },
        ],
    },
    LexiconEntry {
        key: "almond",
        display_en: "Almond",
        display_ko: "아몬드",
        definition: "A sweet, light brown, woody, and buttery aromatic with floral and fruity notes that may include rose, cherry, and apricot. It is also astringent and may be slightly smoky.",
        references: &[
            LexiconReference {
                reference: "Le Nez du Café no. 27 \"roasted almonds\"",
                intensity: "Aroma: 7.0",
                preparation: "Place 1 drop of essence on a cotton ball in a large snifter. Cover.",
            },
            LexiconReference {
                reference: "FlavorActiV \"almond\" (benzaldehyde)",
                intensity: "*",
                preparation: "Prepare according to FlavorActiV package instructions.",
            },
        ],
    },
    LexiconEntry {
        key: "animalic",
        display_en: "Animalic",
        display_ko: "동물성",
        definition: "A combination of the aromatics associated with farm animals and live-animal habitation.",
        references: &[LexiconReference {
            reference: "Unflavored gelatin",
            intensity: "Aroma: 3.0",
            preparation: "Dissolve 1 bag of gelatin (1/4 ounce) in 2 cups distilled water. Place ¼ cup of gelatin water in a medium snifter. Cover.",
        }],
    },
    LexiconEntry {
        key: "anise",
        display_en: "Anise",
        display_ko: "아니스",
        definition: "A pungent, sweet, brown, caramelized aromatic that may contain petroleum, medicinal, and floral notes.",
        references: &[LexiconReference {
            reference: "Tone's Pure Anise Extract",
            intensity: "Aroma: 7.5",
            preparation: "Place 1 drop of anise extract on a cotton ball in a large snifter. Cover.",
        }],
    },
    LexiconEntry {
        key: "apple",
        display_en: "Apple",
        display_ko: "사과",
        definition: "A sweet, light, fruity, somewhat floral aromatic commonly associated with fresh or processed apples.",
        references: &[
            LexiconReference {
                reference: "Le Nez du Café n.17 \"apple\"",
                intensity: "Aroma: 5.0",
                preparation: "Place 1 drop of essence on a cotton ball in a large snifter. Cover.",
            },
            LexiconReference {
                reference: "Gerber 2nd Foods Applesauce",
                intensity: "Flavor: 6.0",
                preparation: "Serve applesauce in a 1-ounce cup. Cover with a plastic lid.",
            },
            LexiconReference {
                reference: "FlavorActiV \"apple\" (ethyl hexanoate)",
                intensity: "*",
                preparation: "Prepare according to FlavorActiV package instructions.",
            },
        ],
    },
    LexiconEntry {
        key: "ashy",
        display_en: "Ashy",
        display_ko: "재",
        definition: "The dry, dusty, dirty, smoky aromatic associated with the residual of burnt products.",
        references: &[
            LexiconReference {
                reference: "Gerkens 10/12 Midnight Black heavily alkalized cocoa powder",
                intensity: "Aroma: 2.5",
                preparation: "Put ½ teaspoon of cocoa powder in a medium snifter. Cover.",
            },
            LexiconReference {
                reference: "Gerkens 10/12 Midnight Black heavily alkalized cocoa powder",
                intensity: "Flavor: 3.5",
                preparation: "Mix ¼ teaspoon cocoa powder with 100 milliliters water. Serve in a 1-ounce cup. Cover with a plastic lid.",
            },
            LexiconReference {
                reference: "Benzyl disulfide",
                intensity: "Aroma: 4.0",
                preparation: "Place 0.1 gram of benzyl disulfide in a medium snifter. Cover.",
            },
            LexiconReference {
                reference: "Paper ashes",
                intensity: "Aroma: 4.0",
                preparation: "Obtain ashes from burned white paper and place in 2-ounce glass jars with screw-on type lids. Fill jars approximately 1/3 full. This may be prepared several days in advance and stored at room temperature, tightly sealed. Prepare one jar for every three panelists.",
            },
        ],
    },
    LexiconEntry {
        key: "beany",
        display_en: "Beany",
        display_ko: "생두/콩",
        definition: "An aromatic characteristic of beans and bean products that contains musty/earthy, musty/dusty, sour aromatic, bitter aromatic, starchy, and green/peapod, nutty or brown elements.",
        references: &[
            LexiconReference {
                reference: "Bush's Pinto Beans (canned)",
                intensity: "Aroma: 7.0",
                preparation: "Drain beans and rinse with de-ionized water. Place 1 tablespoon in a medium snifter at room temperature. Cover.",
            },
            LexiconReference {
                reference: "Bush's Pinto Beans (canned)",
                intensity: "Flavor: 7.5",
                preparation: "Drain beans and rinse with de-ionized water. Serve in 1-ounce cups. Cover with a plastic lid.",
            },
        ],
    },
    LexiconEntry {
        key: "bitter",
        display_en: "Bitter",
        display_ko: "쓴",
        definition: "The fundamental taste factor associated with a caffeine solution.",
        references: &[
            LexiconReference {
                reference: "0.01% caffeine solution",
                intensity: "Flavor: 2.0",
                preparation: "Serve solution in a 1-ounce cup. Cover with a plastic lid.",
            },
            LexiconReference {
                reference: "0.02% caffeine solution",
                intensity: "Flavor: 3.5",
                preparation: "Serve solution in a 1-ounce cup. Cover with a plastic lid.",
            },
            LexiconReference {
                reference: "0.035 % caffeine solution",
                intensity: "Flavor: 5.0",
                preparation: "Serve solution in a 1-ounce cup. Cover with a plastic lid.",
            },
            LexiconReference {
                reference: "0.05% caffeine solution",
                intensity: "Flavor: 6.5",
                preparation: "Serve solution in a 1-ounce cup. Cover with a plastic lid.",
            },
            LexiconReference {
                reference: "FlavorActiv \"bitter\" (iso-alpha-acids)",
                intensity: "*",
                preparation: "Prepare according to FlavorActiV package instructions",
            },
        ],
    },
    LexiconEntry {
        key: "black tea",
        display_en: "Black Tea",
        display_ko: "홍차",
        definition: "A somewhat brown, musty, dried plant and dried bark aromatic associated with the oxidization of tea leaves.",
        references: &[
            LexiconReference {
                reference: "Lipton Black Tea",
                intensity: "Aroma: 8.0",
                preparation: "Cut open 1 tea bag. Pour the tea leaves into medium snifters. Place 1 teaspoon of hot water over leaves immediately before serving.",
            },
            LexiconReference {
                reference: "Lipton Black Tea",
                intensity: "Flavor: 7.0",
                preparation: "Place 1 tea bag in 1 cup of boiling water. Brew for 5 minutes. Let cool. Serve brewed tea in a 1-ounce cup. Cover with a plastic lid.",
            },
        ],
    },
    LexiconEntry {
        key: "blackberry",
        display_en: "Blackberry",
        display_ko: "블랙베리",
        definition: "The sweet, dark, fruity, floral, slightly sour, somewhat woody aromatic associated with blackberries.",
        references: &[LexiconReference {
            reference: "Smucker's Blackberry Jam",
            intensity: "Flavor: 5.5",
            preparation: "Serve jam in a 1-ounce cup. Cover with a plastic lid.",
        }],
    },
    LexiconEntry {
        key: "blueberry",
        display_en: "Blueberry",
        display_ko: "블루베리",
        definition: "The slightly dark, fruity, sweet, slightly sour, musty, dusty, floral aromatic associated with blueberry.",
        references: &[
            LexiconReference {
                reference: "Oregon Fruit Products Blueberries",
                intensity: "Aroma: 6.5",
                preparation: "Put 1 teaspoon of syrup from canned blueberries in a medium snifter. Cover.",
            },
            LexiconReference {
                reference: "in Light Syrup (canned)",
                intensity: "Flavor: 6.0",
                preparation: "Serve blueberries in a 1-ounce cup. Cover with a plastic lid.",
            },
        ],
    },
    LexiconEntry {
        key: "brown roast",
        display_en: "Brown, Roast",
        display_ko: "강배전 향",
        definition: "A rich, full, round aromatic impression always characterized as some degree of darkness, generally associated with attributes such as toasted, nutty, roasted, and sweet.",
        references: &[
            LexiconReference {
                reference: "Bush's Pinto Beans (canned)",
                intensity: "Aroma: 6.0",
                preparation: "Place 1 tablespoon in a medium snifter at room temperature. Cover.",
            },
            LexiconReference {
                reference: "Bush's Pinto Beans (canned)",
                intensity: "Flavor: 3.0",
                preparation: "Drain beans and rinse with de-ionized water. Serve in a 1-ounce cup. Cover with a plastic lid.",
            },
            LexiconReference {
                reference: "C&H Pure Cane Sugar, Golden Brown",
                intensity: "Aroma: 3.0",
                preparation: "Place 1 teaspoon of sugar in a medium snifter. Cover.",
            },
            LexiconReference {
                reference: "C&H Pure Cane Sugar, Golden Brown",
                intensity: "Flavor: 7.0",
                preparation: "Place 1 teaspoon of sugar in a 1-ounce cup. Cover with a plastic lid.",
            },
        ],
    },
    LexiconEntry {
        key: "butyric acid",
        display_en: "Butyric Acid",
        display_ko: "부티르산",
        definition: "A sour, fermented-dairy aromatic associated with certain aged cheeses such as Parmesan.",
        references: &[
            LexiconReference {
                reference: "0.4 µl/l butyric acid solution",
                intensity: "Aroma: 2.5",
                preparation: "Serve in a 1-ounce cup. Cover with a plastic lid.",
            },
            LexiconReference {
                reference: "0.4 µl/l butyric acid solution",
                intensity: "Flavor: 3.0",
                preparation: "Serve in a 1-ounce cup. Cover with a plastic lid.",
            },
            LexiconReference {
                reference: "FlavorActiV \"butyric\" (butyric acid)",
                intensity: "*",
                preparation: "Prepare according to FlavorActiV package instructions.",
            },
        ],
    },
    LexiconEntry {
        key: "caramelized",
        display_en: "Caramelized",
        display_ko: "캐러멜",
        definition: "A round, full-bodied, medium brown, sweet aromatic associated with cooked sugars and other carbohydrates. Does not include burnt or scorched notes.",
        references: &[
            LexiconReference {
                reference: "Le Nez du Café no. 25 \"caramel\"",
                intensity: "Aroma: 8.0",
                preparation: "Place 1 drop of essence on a cotton ball in a large snifter. Cover.",
            },
            LexiconReference {
                reference: "C&H Pure Cane Sugar, Golden Brown",
                intensity: "Flavor: 2.5",
                preparation: "Place 2 teaspoons sugar in 1 cup water. Serve 1 teaspoon in a 1-ounce cup. Cover with a plastic lid.",
            },
            LexiconReference {
                reference: "C&H Pure Cane Sugar, Golden Brown",
                intensity: "Flavor: 4.5",
                preparation: "Make 60% solution by dissolving 60 grams brown sugar in 1 liter water. Serve 1 teaspoon in a 1-ounce cup. Cover with a plastic lid.",
            },
            LexiconReference {
                reference: "Caramelized white table cane sugar",
                intensity: "Flavor: 7.5",
                preparation: "Place 1 cup white table sugar in a heavy saucepan. Cook over low-to- medium heat, stirring constantly with a wooden spoon, until sugar is melted. When it has turned light amber in color, remove from heat and pour onto wax paper. Be very careful—melted sugar is VERY HOT. Let harden. Break cooled, solidified sugar into pieces and store in a labeled airtight container. Serve a few small pieces in a 1-ounce cup. Cover with a plastic lid.",
            },
        ],
    },
    LexiconEntry {
        key: "cardboard",
        display_en: "Cardboard",
        display_ko: "골판지",
        definition: "The aromatic associated with cardboard or paper packaging.",
        references: &[LexiconReference {
            reference: "Cardboard",
            intensity: "Aroma: 7.5",
            preparation: "Cut a 2-inch square of cardboard. Place in 1/2 cup water. Serve in a medium snifter. Cover.",
        }],
    },
    LexiconEntry {
        key: "chamomile",
        display_en: "Chamomile",
        display_ko: "캐모마일",
        definition: "The sweet, slightly floral/fruity, somewhat woody green associated with chamomile.",
        references: &[
            LexiconReference {
                reference: "Celestial Seasonings Chamomile Tea",
                intensity: "Aroma: 5.0",
                preparation: "Place 1 tea bag in 1 cup of boiling water. Brew for 5 minutes. Let cool. Serve 1/4 cup of the brewed tea in a medium snifter. Cover.",
            },
            LexiconReference {
                reference: "Celestial Seasonings Chamomile Tea",
                intensity: "Flavor: 5.0",
                preparation: "Place 1 tea bag in 1 cup of boiling water. Brew for 5 minutes. Let cool. Serve brewed tea in a 1-ounce cup. Cover with a plastic lid.",
            },
        ],
    },
    LexiconEntry {
        key: "cherry",
        display_en: "Cherry",
        display_ko: "체리",
        definition: "The sour, fruity, slightly bitter, floral aromatic associated with cherries.",
        references: &[LexiconReference {
            reference: "R.W. Knudsen Just Tart Cherry Juice",
            intensity: "Flavor: 4.0",
            preparation: "Mix 1 part cherry juice with 2 parts water. Serve in a 1-ounce cup. Cover with a plastic lid.",
        }],
    },
    LexiconEntry {
        key: "chocolate",
        display_en: "Chocolate",
        display_ko: "초콜릿",
        definition: "A blend of cocoa, including cocoa butter and dark roast aromatics at varying intensities.",
        references: &[
            LexiconReference {
                reference: "Nestle Toll House Semi-Sweet Chocolate Morsels",
                intensity: "Aroma: 8.0",
                preparation: "Chop the chocolate chips and place ¼ cup in a medium snifter. Cover.",
            },
            LexiconReference {
                reference: "Nestle Toll House Semi-Sweet Chocolate Morsels",
                intensity: "Flavor: 7.5",
                preparation: "Place 1 teaspoon of chocolate in a 1-ounce cup. Cover with a plastic lid. During the tasting session, taste one chip per sample.",
            },
        ],
    },
    LexiconEntry {
        key: "cinnamon",
        display_en: "Cinnamon",
        display_ko: "시나몬",
        definition: "A sweet, brown, slightly woody, slightly pungent, spicy aromatic.",
        references: &[LexiconReference {
            reference: "McCormick Ground Cinnamon",
            intensity: "Aroma: 13.0",
            preparation: "Place ¼ teaspoon of cinnamon in a medium snifter. Cover.",
        }],
    },
    LexiconEntry {
        key: "citric acid",
        display_en: "Citric Acid",
        display_ko: "구연산",
        definition: "A mild, clean, sour aromatic with slight citrus notes accompanied by astringency.",
        references: &[
            LexiconReference {
                reference: "0.025 % citric acid solution",
                intensity: "Aroma: 0.0",
                preparation: "Serve in a 1-ounce cup. Cover with a plastic lid.",
            },
            LexiconReference {
                reference: "0.025 % citric acid solution",
                intensity: "Flavor: 2.5",
                preparation: "Serve in a 1-ounce cup. Cover with a plastic lid.",
            },
            LexiconReference {
                reference: "0.05 % citric acid solution",
                intensity: "Aroma: 0.0",
                preparation: "Serve in a 1-ounce cup. Cover with a plastic lid.",
            },
            LexiconReference {
                reference: "0.05 % citric acid solution",
                intensity: "Flavor: 3.5",
                preparation: "Serve in a 1-ounce cup. Cover with a plastic lid.",
            },
        ],
    },
    LexiconEntry {
        key: "clove",
        display_en: "Clove",
        display_ko: "정향",
        definition: "A sweet, brown, spicy, pungent, floral, citrus, medicinal, and slightly minty aromatic.",
        references: &[LexiconReference {
            reference: "Le Nez du Café no. 7 \"clove\" n.7",
            intensity: "Aroma: 6.5",
            preparation: "Place 1 drop of essence on a cotton ball in a large snifter. Cover.",
        }],
    },
    LexiconEntry {
        key: "coconut",
        display_en: "Coconut",
        display_ko: "코코넛",
        definition: "The slightly sweet, nutty, somewhat woody aromatic associated with coconut.",
        references: &[
            LexiconReference {
                reference: "Coconut imitation extract",
                intensity: "Aroma: 7.5",
                preparation: "Place 1 drop of coconut extract on a cotton ball in a medium snifter. Cover.",
            },
            LexiconReference {
                reference: "FlavorActiV \"coconut\" (whiskey lactone)",
                intensity: "*",
                preparation: "Prepare according to FlavorActiV package instructions.",
            },
        ],
    },
    LexiconEntry {
        key: "dark chocolate",
        display_en: "Dark Chocolate",
        display_ko: "다크 초콜릿",
        definition: "A high-intensity blend of cocoa and cocoa butter that may include dark roast, spicy, burnt, and musty notes with increased astringency and bitterness.",
        references: &[
            LexiconReference {
                reference: "Lindt Excellence 90% Cocoa Supreme Dark chocolate bar",
                intensity: "Aroma: 6.0",
                preparation: "Chop the chocolate and put 1 teaspoon in a medium snifter. Cover.",
            },
            LexiconReference {
                reference: "Lindt Excellence 90% Cocoa Supreme Dark chocolate bar",
                intensity: "Flavor: 11.0",
                preparation: "Serve three 1/2-inch squares of chocolate in a 1-ounce cup. Cover with a plastic lid.",
            },
            LexiconReference {
                reference: "Dove Promises Silky Smooth Dark Chocolate (individually wrapped bite-sized bars)",
                intensity: "Flavor: 8.5",
                preparation: "Serve one chocolate in snack-size Ziploc bag.",
            },
        ],
    },
    LexiconEntry {
        key: "dark green",
        display_en: "Dark Green",
        display_ko: "짙은 녹색",
        definition: "The aromatic commonly associated with cooked green vegetables such as spinach, kale, or green beans that may include bitter, sweet, dusty, musty, or earthy elements, and may have a dark, heavy impression.",
        references: &[
            LexiconReference {
                reference: "Green Giant Cut Green Beans (canned, liquid of)",
                intensity: "Aroma: 5.0",
                preparation: "Place 1 tablespoon of liquid from canned vegetables in a medium snifter. Cover.",
            },
            LexiconReference {
                reference: "Green Giant Cut Green Beans (canned, liquid of)",
                intensity: "Flavor: 6.0",
                preparation: "Serve liquid from canned vegetables in 1-ounce cup. Cover with a plastic lid.",
            },
            LexiconReference {
                reference: "Del Monte Leaf Spinach (canned, liquid of)",
                intensity: "Aroma: 7.0",
                preparation: "Place 1 tablespoon of liquid from canned vegetables in a medium snifter. Cover.",
            },
            LexiconReference {
                reference: "Del Monte Leaf Spinach (canned, liquid of)",
                intensity: "Flavor: 6.0",
                preparation: "Serve liquid from canned vegetables in 1-ounce cup. Cover with a plastic lid.",
            },
        ],
    },
    LexiconEntry {
        key: "fermented",
        display_en: "Fermented",
        display_ko: "발효",
        definition: "The pungent, sweet, slightly sour, sometimes yeasty, alcohol-like aromatic characteristic of fermented fruits or sugar or over-proofed dough.",
        references: &[
            LexiconReference {
                reference: "Guinness Extra Stout beer",
                intensity: "Aroma: 5.0",
                preparation: "Fill 2-ounce aroma jars approximated 1/3 full. Prepare one jar for every three participants. This may be prepared 24 hours in advance and left at room temperature.",
            },
            LexiconReference {
                reference: "Fermented grass",
                intensity: "Aroma: 7.0",
                preparation: "Fill 2-ounce glass jars half full with grass and seal tightly with screw-on lids. Leave in airtight container for 2 weeks to ferment. Serve in jar; prepare one jar for every three panelists.",
            },
            LexiconReference {
                reference: "FlavorActiV \"fermented\" (ethyl isovalerate)",
                intensity: "*",
                preparation: "Prepare according to FlavorActiV package instructions.",
            },
        ],
    },
    LexiconEntry {
        key: "fresh",
        display_en: "Fresh",
        display_ko: "신선한 풀",
        definition: "A green aromatic associated with newly cut grass and leafy plants, characterized by a sweet and pungent character.",
        references: &[
            LexiconReference {
                reference: "Fresh green grass",
                intensity: "Aroma: 7.0",
                preparation: "Break in half 5 pieces of grass and place into a medium snifter. Cover. Prepare one snifter for every three panelists. Prepare on the day of evaluation so the grass does not ferment and change aroma.",
            },
            LexiconReference {
                reference: "FlavorActiV \"freshly cut grass\" (cis-3-hexanol)",
                intensity: "*",
                preparation: "Prepare according to FlavorActiV package instructions.",
            },
        ],
    },
    LexiconEntry {
        key: "grain",
        display_en: "Grain",
        display_ko: "곡물",
        definition: "The light brown, dusty, musty, sweet aromatic associated with grains.",
        references: &[
            LexiconReference {
                reference: "Mixture of General Mills Rice Chex, General Mills Wheaties and Quaker Quick Oats cereals",
                intensity: "Aroma: 5.0",
                preparation: "Mix together ½ cup of each kind of cereal. Put in a blender and \"pulse\" blend into small particles. Place 1 tablespoon in a medium snifter. Cover.",
            },
            LexiconReference {
                reference: "Mixture of General Mills Rice Chex, General Mills Wheaties and Quaker Quick Oats cereals",
                intensity: "Flavor: 8.0",
                preparation: "Mix together ½ cup of each kind of cereal. Put in a blender and \"pulse\" blend into small particles. Serve 1 teaspoon in a 1-ounce cup. Cover with a plastic lid.",
            },
        ],
    },
    LexiconEntry {
        key: "grape",
        display_en: "Grape",
        display_ko: "포도",
        definition: "The sweet, fruity, floral, slightly sour, musty aromatic commonly associated with grapes.",
        references: &[
            LexiconReference {
                reference: "Welch's 100% Juice Unfiltered Concord Grape",
                intensity: "Flavor: 5.0",
                preparation: "Mix 1 part grape juice with 1 part water. Serve in a 1-ounce cup. Cover with a plastic lid.",
            },
            LexiconReference {
                reference: "FlavorActiV \"grape\" (methyl anthranilate)",
                intensity: "*",
                preparation: "Prepare according to FlavorActiV package instructions.",
            },
        ],
    },
    LexiconEntry {
        key: "grapefruit",
        display_en: "Grapefruit",
        display_ko: "자몽",
        definition: "The citric, sour, bitter, astringent, peely, sharp, slightly sweet aromatic associated with grapefruit.",
        references: &[
            LexiconReference {
                reference: "Ocean Spray 100% White Grapefruit Juice",
                intensity: "Flavor: 11.0",
                preparation: "Serve juice in a 1-ounce cup. Cover with a plastic lid.",
            },
            LexiconReference {
                reference: "Kroger 100% White Grapefruit Juice",
                intensity: "Flavor: 13.5",
                preparation: "Serve juice in a 1-ounce cup. Cover with a plastic lid.",
            },
        ],
    },
    LexiconEntry {
        key: "hay like",
        display_en: "Hay-like",
        display_ko: "건초",
        definition: "The lightly sweet, dry, dusty aromatic with slight green character associated with dry grasses.",
        references: &[LexiconReference {
            reference: "McCormick Parsley Flakes",
            intensity: "Aroma: 7.5",
            preparation: "Place 1 teaspoon of flakes in a medium snifter. Cover.",
        }],
    },
    LexiconEntry {
        key: "hazelnut",
        display_en: "Hazelnut",
        display_ko: "헤이즐넛",
        definition: "A woody, brown, sweet, musty/earthy, slightly cedar aromatic. May include floral, beany, oily, astringent, and bitter flavor notes.",
        references: &[
            LexiconReference {
                reference: "Le Nez du Café no. 29 \"roasted hazelnuts\"",
                intensity: "Aroma: 5.5",
                preparation: "Place 1 drop of essence on a cotton ball in a large snifter. Cover.",
            },
            LexiconReference {
                reference: "McCormick Imitation Hazelnut Extract, in milk",
                intensity: "Flavor: 3.5",
                preparation: "Place ⅛ teaspoon of hazelnut extract in 1 cup of whole milk. Cover with a plastic lid.",
            },
            LexiconReference {
                reference: "McCormick Imitation Hazelnut Extract, in milk",
                intensity: "Flavor: 6.0",
                preparation: "Place ¼ teaspoon of hazelnut extract in 1 cup of whole milk. Cover with a plastic lid.",
            },
        ],
    },
    LexiconEntry {
        key: "herb like",
        display_en: "Herb-like",
        display_ko: "허브",
        definition: "The aromatic commonly associated with green herbs that may be characterized as sweet, slightly pungent, and slightly bitter. May or may not include green or brown notes.",
        references: &[
            LexiconReference {
                reference: "Mixture of McCormick Bay Leaves, McCormick Ground Thyme, and McCormick Basil Leaves",
                intensity: "Aroma: 6.0",
                preparation: "Mix together 0.5 grams of each herb. Break the bay leaves into smaller pieces with your hands first, and then grind all the herbs together using a mortar and pestle. Add 100 milliliters of water. Mix well. Put 5 milliliters of herb water in a medium snifter, and add 200 milliliters of water. Cover.",
            },
            LexiconReference {
                reference: "Mixture of McCormick Bay Leaves, McCormick Ground Thyme, and McCormick Basil Leaves",
                intensity: "Flavor: 5.0",
                preparation: "Mix together 0.5 grams of each herb. Break the bay leaves into smaller pieces with your hands first, and then grind all the herbs together using a mortar and pestle. Add 100 milliliters of water. Mix well. Mix 5 milliliters of herb water with 200 milliliters of water and serve in a 1-ounce cup. Cover with a plastic lid.",
            },
        ],
    },
    LexiconEntry {
        key: "honey",
        display_en: "Honey",
        display_ko: "꿀",
        definition: "Sweet, light brown, slightly spicy aromatic associated with honey.",
        references: &[
            LexiconReference {
                reference: "Busy Bee Pure Clover Honey",
                intensity: "Aroma: 6.0",
                preparation: "Dissolve 1 tablespoon honey in 250 milliliters of hot water. Serve ¼ cup in a medium snifter. Cover.",
            },
            LexiconReference {
                reference: "Busy Bee Pure Clover Honey",
                intensity: "Flavor: 6.5",
                preparation: "Dissolve 1 tablespoon honey in 250 milliliters of hot water. Serve in a 1-ounce cup. Cover with a plastic lid.",
            },
        ],
    },
    LexiconEntry {
        key: "isovaleric acid",
        display_en: "Isovaleric Acid",
        display_ko: "이소발레르산",
        definition: "A pungent, sour aromatic associated with sweaty, perspiration-generated foot odor and certain aged cheeses such as Romano.",
        references: &[
            LexiconReference {
                reference: "0.2 µl/l isovaleric acid solution",
                intensity: "Aroma: 3.0",
                preparation: "Serve in a 1-ounce cup. Cover with a plastic lid.",
            },
            LexiconReference {
                reference: "0.2 µl/l isovaleric acid solution",
                intensity: "Flavor: 4.0",
                preparation: "Serve in a 1-ounce cup. Cover with a plastic lid.",
            },
            LexiconReference {
                reference: "FlavorActiV \"isovaleric (cheese)\" (isovaleric acid)",
                intensity: "*",
                preparation: "Prepare according to FlavorActiV package instructions.",
            },
        ],
    },
    LexiconEntry {
        key: "jasmine",
        display_en: "Jasmine",
        display_ko: "자스민",
        definition: "An intense, slightly pungent, sweet, floral aromatic with underlying green, musty/dusty notes.",
        references: &[
            LexiconReference {
                reference: "Jasmine extract",
                intensity: "Aroma: 8.5",
                preparation: "Place 1 drop of jasmine extract on a cotton ball in a medium snifter. Cover.",
            },
            LexiconReference {
                reference: "FlavorActiV \"indole\"",
                intensity: "*",
                preparation: "Prepare according to FlavorActiV package instructions.",
            },
        ],
    },
    LexiconEntry {
        key: "lemon",
        display_en: "Lemon",
        display_ko: "레몬",
        definition: "The citric, sour, astringent, slightly sweet, peely and somewhat floral aromatic associated with lemon.",
        references: &[
            LexiconReference {
                reference: "Fresh lemon juice",
                intensity: "Aroma: 5.0",
                preparation: "Juice a lemon. Dilute with water, 1 part juice to 4 parts water. Pour ¼ cup in a medium snifter. Cover.",
            },
            LexiconReference {
                reference: "Fresh lemon juice",
                intensity: "Flavor: 7.0",
                preparation: "Juice a lemon. Dilute with water, 1 part juice to 4 parts water. Serve in a 1-ounce cup. Cover with a plastic lid.",
            },
            LexiconReference {
                reference: "Le Nez du Café n. 15 ‘lemon'",
                intensity: "Aroma: 5.5",
                preparation: "Place 1 drop of essence on a cotton ball in a large snifter. Cover.",
            },
        ],
    },
    LexiconEntry {
        key: "lime",
        display_en: "Lime",
        display_ko: "라임",
        definition: "The citric, sour, astringent, bitter, green, peely, sharp and somewhat floral aromatic associated with limes.",
        references: &[
            LexiconReference {
                reference: "Lime peel",
                intensity: "Aroma: 6.5",
                preparation: "Put 0.25 grams lime peel in a medium snifter. Cover.",
            },
            LexiconReference {
                reference: "ReaLime 100% Lime Juice",
                intensity: "Flavor: 7.0",
                preparation: "Serve juice in a 1-ounce cup. Cover with a plastic lid.",
            },
        ],
    },
    LexiconEntry {
        key: "malic acid",
        display_en: "Malic Acid",
        display_ko: "사과산",
        definition: "A sour, sharp, somewhat fruity aromatic accompanied by astringency.",
        references: &[
            LexiconReference {
                reference: "0.5 g/l malic acid solution",
                intensity: "Flavor: 3.0",
                preparation: "Serve in a 1-ounce cup. Cover with a plastic lid.",
            },
            LexiconReference {
                reference: "1.0 g/l malic acid solution",
                intensity: "Flavor: 5.0",
                preparation: "Serve in a 1-ounce cup. Cover with a plastic lid.",
            },
        ],
    },
    LexiconEntry {
        key: "malt",
        display_en: "Malt",
        display_ko: "몰트",
        definition: "The light brown, dusty, musty, sweet, sour and or slightly fermented aromatic associated with grains.",
        references: &[
            LexiconReference {
                reference: "Post Grape-Nuts cereal",
                intensity: "Aroma: 3.5",
                preparation: "Place 1 tablespoon of cereal in a medium snifter. Cover.",
            },
            LexiconReference {
                reference: "Post Grape-Nuts cereal",
                intensity: "Flavor: 8.0",
                preparation: "Serve cereal in a 1-ounce cup. Cover with a plastic lid.",
            },
        ],
    },
    LexiconEntry {
        key: "maple syrup",
        display_en: "Maple Syrup",
        display_ko: "메이플 시럽",
        definition: "A woody, sweet, caramelized, brown, slightly green aromatic associated with maple syrup.",
        references: &[
            LexiconReference {
                reference: "Le Nez du Café no. 24 \"maple syrup\"",
                intensity: "Aroma: 7.0",
                preparation: "Place 1 drop of essence on a cotton ball in a large snifter. Cover.",
            },
            LexiconReference {
                reference: "Maple Grove Farms Pure Maple Syrup Medium Amber",
                intensity: "Flavor: 5.0",
                preparation: "Serve 1 teaspoon maple syrup in a 1-ounce cup. Cover with a plastic lid.",
            },
        ],
    },
    LexiconEntry {
        key: "meaty brothy",
        display_en: "Meaty / Brothy",
        display_ko: "고기 육수",
        definition: "The aromatic associated with boiled meat, soup, or stock, with weak meaty notes.",
        references: &[],
    },
    LexiconEntry {
        key: "medicinal",
        display_en: "Medicinal",
        display_ko: "약품",
        definition: "A clean, sterile aromatic characteristic of antiseptic-like products such as Band-Aids, alcohol, and iodine.",
        references: &[
            LexiconReference {
                reference: "Iodine",
                intensity: "Aroma: 3.0",
                preparation: "Serve 1/4 cup iodine in a medium snifter. Cover.",
            },
            LexiconReference {
                reference: "Alcohol",
                intensity: "Aroma: 5.0",
                preparation: "Serve 1/4 cup alcohol in a medium snifter. Cover.",
            },
            LexiconReference {
                reference: "Le Nez du Café no. 35 \"medicinal\"",
                intensity: "Aroma: 6.0",
                preparation: "Place 1 drop of essence on a cotton ball in a large snifter. Cover.",
            },
            LexiconReference {
                reference: "Band-Aid Plastic Strips adhesive bandage",
                intensity: "Aroma: 6.0",
                preparation: "Place 1 bandage in a medium snifter. Cover.",
            },
        ],
    },
    LexiconEntry {
        key: "molasses",
        display_en: "Molasses",
        display_ko: "당밀",
        definition: "Dark, caramelized top notes that may include slightly sharp, acrid, and sulfur notes characteristic of molasses.",
        references: &[
            LexiconReference {
                reference: "Grandma's Original Molasses, unsulphured",
                intensity: "Aroma: 6.5",
                preparation: "Mix 2 teaspoons of molasses in 250 milliliters of water. Serve ¼ cup in a medium snifter. Cover.",
            },
            LexiconReference {
                reference: "Grandma's Original Molasses, unsulphured",
                intensity: "Flavor: 6.5",
                preparation: "Mix 2 teaspoons of molasses in 250 milliliters of water. Serve 1 teaspoon molasses in a 1-ounce cup. Cover with a plastic lid.",
            },
        ],
    },
    LexiconEntry {
        key: "moldy damp",
        display_en: "Moldy / Damp",
        display_ko: "습한 곰팡이",
        definition: "The aromatic associated with damp, closed spaces or basements. May be musty, sharp, and slightly green.",
        references: &[
            LexiconReference {
                reference: "2-Ethyl-1-Hexanol 10,000 ppm",
                intensity: "Aroma: 6.0",
                preparation: "Place 1 drop on a cotton ball and serve in a medium snifter. Cover.",
            },
            LexiconReference {
                reference: "2,3,5,6 – Tetrachloroanisole",
                intensity: "Aroma: 10.0",
                preparation: "Place 0.1 gram in a medium snifter. Cover.",
            },
            LexiconReference {
                reference: "FlavorActiV \"moldy-damp\" (2, 4, 6 trichloroanisole)",
                intensity: "*",
                preparation: "Prepare according to FlavorActiV package instructions.",
            },
        ],
    },
    LexiconEntry {
        key: "musty dusty",
        display_en: "Musty / Dusty",
        display_ko: "먼지",
        definition: "The aromatic associated with dry, closed-air spaces such as attics and closets. May have elements of dry, musty, papery, dry soil, or grain.",
        references: &[
            LexiconReference {
                reference: "Kretschmer Wheat Germ",
                intensity: "Aroma: 5.0",
                preparation: "Serve 1 tablespoon wheat germ in a medium snifter. Cover.",
            },
            LexiconReference {
                reference: "2, 3, 4 – Trimethoxybenzaldehyde",
                intensity: "Aroma: 10.0",
                preparation: "Place 0.1 gram in a medium snifter. Cover.",
            },
            LexiconReference {
                reference: "FlavorActiV \"dry earth\" (geosmin)",
                intensity: "*",
                preparation: "Prepare according to FlavorActiV package instructions.",
            },
        ],
    },
    LexiconEntry {
        key: "musty earthy",
        display_en: "Musty / Earthy",
        display_ko: "흙내음",
        definition: "The somewhat sweet, heavy aromatic associated with decaying vegetation and damp, black soil.",
        references: &[
            LexiconReference {
                reference: "Miracle-Gro Potting Mix soil",
                intensity: "Aroma: 9.0",
                preparation: "Fill a 2-ounce glass jar half full with potting soil and seal tightly with screw-on type lid. Prepare one jar for every three panelists.",
            },
            LexiconReference {
                reference: "Le Nez du Café no. 1 \"earthy\"",
                intensity: "Aroma: 12.0",
                preparation: "Place 1 drop of essence on a cotton ball in a large snifter. Cover.",
            },
            LexiconReference {
                reference: "FlavorActiV \"wet earthy\" (2-ethyl fenchol)",
                intensity: "*",
                preparation: "Prepare according to FlavorActiV package instructions.",
            },
        ],
    },
    LexiconEntry {
        key: "nutmeg",
        display_en: "Nutmeg",
        display_ko: "육두구",
        definition: "A wet, brown, woody, pungent, petroleum-like, heavy aromatic with a slightly lemony impression.",
        references: &[LexiconReference {
            reference: "McCormick Ground Nutmeg",
            intensity: "Aroma: 9.0",
            preparation: "Place ¼ teaspoon nutmeg in a covered medium snifter. Cover.",
        }],
    },
    LexiconEntry {
        key: "olive oil",
        display_en: "Olive Oil",
        display_ko: "올리브오일",
        definition: "A light, oily aromatic which may have buttery, green, peppery, bitter, and sweet notes.",
        references: &[LexiconReference {
            reference: "Bertolli Extra Virgin Olive Oil",
            intensity: "Aroma: 8.5",
            preparation: "Put 1 tablespoon in a medium snifter. Cover.",
        }],
    },
    LexiconEntry {
        key: "orange",
        display_en: "Orange",
        display_ko: "오렌지",
        definition: "The citric, sweet, floral, slightly sour aromatic associated with oranges, which may include bitter, peely, and astringent notes.",
        references: &[LexiconReference {
            reference: "Tropicana Pure Premium Original 100% No Pulp Orange Juice",
            intensity: "Flavor:10.0",
            preparation: "Serve juice in a 1-ounce cup. Cover with a plastic lid.",
        }],
    },
    LexiconEntry {
        key: "overall sweet",
        display_en: "Overall Sweet",
        display_ko: "전반적 단맛",
        definition: "The perception of a combination of sweet taste and aromatics.",
        references: &[
            LexiconReference {
                reference: "Post Shredded Wheat",
                intensity: "Flavor: 1.5",
                preparation: "Serve 2 tablespoons in a 3.25-ounce cup. Cover with a plastic lid.",
            },
            LexiconReference {
                reference: "General Mills Wheaties",
                intensity: "Flavor: 3.0",
                preparation: "Serve 2 tablespoons in a 3.25-ounce cup. Cover with a plastic lid.",
            },
            LexiconReference {
                reference: "Nabisco Lorna Doone Cookies",
                intensity: "Flavor: 5.0",
                preparation: "Serve 2 cookies in a 3.25-ounce cup. Cover with a plastic lid.",
            },
        ],
    },
    LexiconEntry {
        key: "overripe",
        display_en: "Overripe / Near Fermented",
        display_ko: "과숙",
        definition: "The sweet, slightly sour, damp, musty/earthy aromatic characteristic of fruit or vegetable past their optimum ripeness.",
        references: &[
            LexiconReference {
                reference: "Overripe banana",
                intensity: "Aroma: 6.5",
                preparation: "Freeze an overripe banana. Microwave the frozen banana for 1 minute. Mash the cooked banana. Serve 1 teaspoon of mash in a medium snifter. Cover.",
            },
            LexiconReference {
                reference: "Overripe banana",
                intensity: "Flavor: 6.5",
                preparation: "Freeze an overripe banana. Microwave the frozen banana for 1 minute. Mash the cooked banana. Place mash in a 1-ounce cup. Cover with a plastic lid.",
            },
        ],
    },
    LexiconEntry {
        key: "papery",
        display_en: "Papery",
        display_ko: "종이",
        definition: "The aromatic associated with white paper cups.",
        references: &[
            LexiconReference {
                reference: "Pure Brew coffee filters",
                intensity: "Flavor: 2.5",
                preparation: "Submerge a stack of 15 coffee filters in 48 ounces boiling water overnight. Remove filters and place remaining water into 1-ounce cups. Cover with a plastic lid. This may be prepared in 24 hours advance and stored at room temperature.",
            },
            LexiconReference {
                reference: "FlavorActiV \"papery\" (trans-2-nonenal)",
                intensity: "*",
                preparation: "Prepare according to FlavorActiV package instructions.",
            },
        ],
    },
    LexiconEntry {
        key: "peach",
        display_en: "Peach",
        display_ko: "복숭아",
        definition: "The floral, perfuming, fruity, sweet, slightly sour aromatic associated with peaches.",
        references: &[
            LexiconReference {
                reference: "Fresh peach pit",
                intensity: "Aroma: 8.0",
                preparation: "Put clean peach pit in a medium snifter. Cover.",
            },
            LexiconReference {
                reference: "Jell-O Peach (dry gelatin powder)",
                intensity: "Flavor: 7.0",
                preparation: "Serve dry powder in a 1-ounce cup. Cover with a plastic lid.",
            },
        ],
    },
    LexiconEntry {
        key: "peanuts",
        display_en: "Peanuts",
        display_ko: "땅콩",
        definition: "A sweet, light brown, oily, somewhat musty/dusty, beany aromatic that may be slightly astringent.",
        references: &[
            LexiconReference {
                reference: "Raw blanched bulk peanuts, roasted",
                intensity: "Aroma: 8.5",
                preparation: "Preheat oven to 425°F. Place raw, blanched peanuts in a single layer on a baking sheet lined with parchment paper. Roast for 10 minutes or until peanuts are medium brown in color. Chop peanuts and serve 1 tablespoon in a medium snifter. Cover.",
            },
            LexiconReference {
                reference: "Raw blanched bulk peanuts, roasted",
                intensity: "Flavor: 7.5",
                preparation: "Preheat oven to 425°F. Place raw, blanched peanuts in a single layer on a baking sheet lined with parchment paper. Roast for 10 minutes or until peanuts are medium brown in color. Serve in a 1-ounce cup. Cover with a plastic lid.",
            },
        ],
    },
    LexiconEntry {
        key: "peapod",
        display_en: "Peapod",
        display_ko: "완두콩 껍질",
        definition: "Green aromatic that is sweet, beany, fresh, raw, and musty/earthy.",
        references: &[
            LexiconReference {
                reference: "Le Nez du Café, no. 3 \"garden peas\"",
                intensity: "Aroma: 7.0",
                preparation: "Place 1 drop of essence on a cotton ball in a large snifter. Cover.",
            },
            LexiconReference {
                reference: "FlavorActiV \"under-ripe fruit\" (acetaldehyde)",
                intensity: "*",
                preparation: "Prepare according to FlavorActiV package instructions.",
            },
        ],
    },
    LexiconEntry {
        key: "pear",
        display_en: "Pear",
        display_ko: "배",
        definition: "The sweet, slightly floral, musty, woody, fruity aromatic associated with pears.",
        references: &[LexiconReference {
            reference: "Jumax Pear Nectar (can)",
            intensity: "Flavor: 7.5",
            preparation: "Serve juice in a 1-ounce cup. Cover with a plastic lid.",
        }],
    },
    LexiconEntry {
        key: "pepper",
        display_en: "Pepper",
        display_ko: "후추",
        definition: "The spicy, pungent, musty, and woody aromatic characteristic of ground black pepper.",
        references: &[LexiconReference {
            reference: "McCormick Ground Black Pepper",
            intensity: "Aroma: 13.0",
            preparation: "Place ½ teaspoon pepper in a medium snifter. Cover.",
        }],
    },
    LexiconEntry {
        key: "petroleum",
        display_en: "Petroleum",
        display_ko: "석유",
        definition: "A specific chemical aromatic associated with crude oil and its refined products, which have heavy oil characteristics.",
        references: &[
            LexiconReference {
                reference: "Vaseline petroleum jelly",
                intensity: "Aroma: 3.0",
                preparation: "Place a teaspoon of jelly in a medium snifter. Cover.",
            },
            LexiconReference {
                reference: "FlavorActiV \"diesel/motor fuel\" (p-cymene)",
                intensity: "*",
                preparation: "Prepare according to FlavorActiV package instructions.",
            },
        ],
    },
    LexiconEntry {
        key: "phenolic",
        display_en: "Phenolic",
        display_ko: "페놀",
        definition: "The aromatic described as damp, musty, and like animal hide. Reminiscent of a tack room.",
        references: &[
            LexiconReference {
                reference: "Phenylacetic acid",
                intensity: "Aroma: 6.0",
                preparation: "Serve 0.15g of phenylacetic acid in a medium snifter. Cover.",
            },
            LexiconReference {
                reference: "FlavorActiV \"medicinal (o-cresol)\" (Methyl Phenol)",
                intensity: "*",
                preparation: "Prepare according to FlavorActiV package instructions.",
            },
        ],
    },
    LexiconEntry {
        key: "pineapple",
        display_en: "Pineapple",
        display_ko: "파인애플",
        definition: "The sweet, slightly sharp, fruity aromatic associated with pineapple.",
        references: &[
            LexiconReference {
                reference: "Dole Pineapple Juice (canned)",
                intensity: "Aroma: 6.5",
                preparation: "Mix 1 part pineapple juice and 1 part water. Serve 1 tablespoon of juice in a medium snifter. Cover.",
            },
            LexiconReference {
                reference: "Dole Pineapple Juice (canned)",
                intensity: "Flavor: 6.0",
                preparation: "Mix 1 part pineapple juice and 1 part water. Serve juice in a 1-ounce cup. Cover with a plastic lid.",
            },
            LexiconReference {
                reference: "FlavorActiV \"pineapple\" (ethyl butyrate)",
                intensity: "*",
                preparation: "Prepare according to FlavorActiV package instructions.",
            },
        ],
    },
    LexiconEntry {
        key: "pipe tobacco",
        display_en: "Pipe Tobacco",
        display_ko: "파이프 담배",
        definition: "The brown, sweet, slightly pungent, fruity, floral, spicy aromatic associated with cured tobacco.",
        references: &[LexiconReference {
            reference: "Carter Hall Pipe Tobacco",
            intensity: "Aroma: 6.5",
            preparation: "Put 1 teaspoon of tobacco in a medium snifter. Cover.",
        }],
    },
    LexiconEntry {
        key: "pomegranate",
        display_en: "Pomegranate",
        display_ko: "석류",
        definition: "A sour, sweet fruity aromatic that may be somewhat dark, musty and earthy, reminiscent of dark fruits and root vegetables such as beets and carrots; may also have an astringent mouthfeel.",
        references: &[
            LexiconReference {
                reference: "R.W. Knudsen Organic Just Pomegranate Juice",
                intensity: "Aroma: 5.5",
                preparation: "Serve 2 tablespoons of juice in a medium snifter. Cover.",
            },
            LexiconReference {
                reference: "R.W. Knudsen Organic Just Pomegranate Juice",
                intensity: "Flavor: 7.5",
                preparation: "Serve the juice in a 1-ounce cup. Cover with a plastic lid.",
            },
        ],
    },
    LexiconEntry {
        key: "prune",
        display_en: "Prune",
        display_ko: "프룬",
        definition: "The sweet, slightly brown, floral, musty and overripe aromatic impression of dark fruit associated with dried plums.",
        references: &[
            LexiconReference {
                reference: "Sun-Maid Prunes",
                intensity: "Aroma: 4.5",
                preparation: "Chop 1/2 cup prunes. Add ¾ cup of water and cook in microwave on high for 2 minutes. Filter with a sieve. Place 1 tablespoon of juice in a medium snifter. Cover.",
            },
            LexiconReference {
                reference: "Sun-Maid Prunes",
                intensity: "Flavor: 5.0",
                preparation: "Chop 1/2 cup prunes. Add ¾ cup of water and cook in microwave on high for 2 minutes. Filter with a sieve. Pour juice into a 1-ounce cup. Cover a with plastic lid.",
            },
        ],
    },
    LexiconEntry {
        key: "pungent",
        display_en: "Pungent",
        display_ko: "톡 쏘는",
        definition: "A sharp, physically penetrating sensation in the nasal cavity.",
        references: &[LexiconReference {
            reference: "Majestic Mountain Sage Orange Essential Oil, Brazil",
            intensity: "Aroma: 5.0",
            preparation: "Mix 1 drop essential oil into 1 tablespoon 3% sucrose solution. Serve in a medium snifter. Cover.",
        }],
    },
    LexiconEntry {
        key: "raisin",
        display_en: "Raisin",
        display_ko: "건포도",
        definition: "The concentrated, sweet, somewhat sour, brown, fruity, floral aromatic characteristic of dried grapes.",
        references: &[
            LexiconReference {
                reference: "Sun-Maid Raisins",
                intensity: "Aroma: 6.0",
                preparation: "Chop 1/2 cup of raisins. Add ¾ cup water and cook in microwave on high for 2 minutes. Filter with a sieve. Place 1 tablespoon of liquid juice in a medium snifter. Cover.",
            },
            LexiconReference {
                reference: "Sun-Maid Raisins",
                intensity: "Flavor: 5.5",
                preparation: "Chop 1/2 cup of raisins. Add ¾ cup water and cook in microwave on high for 2 minutes. Filter with a sieve. Serve juice in a 1-ounce cup. Cover with a plastic lid.",
            },
        ],
    },
    LexiconEntry {
        key: "raspberry",
        display_en: "Raspberry",
        display_ko: "라즈베리",
        definition: "The lightly sweet, fruity, floral, slightly sour and musty aromatic associated with raspberries.",
        references: &[LexiconReference {
            reference: "Jell-O Raspberry (dry gelatin powder)",
            intensity: "Flavor: 6.5",
            preparation: "Served dry powder in a 1-ounce cup. Cover with a plastic lid.",
        }],
    },
    LexiconEntry {
        key: "raw",
        display_en: "Raw",
        display_ko: "풋내",
        definition: "An aromatic associated with uncooked products.",
        references: &[LexiconReference {
            reference: "Fisher Natural Whole Almonds",
            intensity: "Flavor: 3.0",
            preparation: "Serve the almonds in a 1-ounce cup. Cover with a plastic lid.",
        }],
    },
    LexiconEntry {
        key: "rose",
        display_en: "Rose",
        display_ko: "장미",
        definition: "A sweet, soft, slightly musty/dusty floral fragrance associated with fresh or dried roses.",
        references: &[LexiconReference {
            reference: "Rose water",
            intensity: "Aroma: 5.0",
            preparation: "Place 2 drops of rose water on a cotton ball in a medium snifter. Cover.",
        }],
    },
    LexiconEntry {
        key: "rubber",
        display_en: "Rubber",
        display_ko: "고무",
        definition: "A dark, heavy, slightly sharp, and pungent aromatic associated with rubber.",
        references: &[LexiconReference {
            reference: "A&W Rubber Bands",
            intensity: "Aroma: 5.0",
            preparation: "Place 10 grams of rubber bands in a medium snifter. Cover.",
        }],
    },
    LexiconEntry {
        key: "salty",
        display_en: "Salty",
        display_ko: "짠",
        definition: "A fundamental taste factor of which sodium chloride is typical.",
        references: &[
            LexiconReference {
                reference: "0.15% sodium chloride solution",
                intensity: "Flavor: 1.5",
                preparation: "Serve solution in a 1-ounce cup. Cover with a plastic lid.",
            },
            LexiconReference {
                reference: "FlavorActiV \"salty\" (sodium chloride)",
                intensity: "*",
                preparation: "Prepare according to FlavorActiV package instructions.",
            },
        ],
    },
    LexiconEntry {
        key: "skunky",
        display_en: "Skunky",
        display_ko: "스컹크",
        definition: "A combination of aromatics associated with skunks.",
        references: &[LexiconReference {
            reference: "Latex balloon",
            intensity: "Aroma: 2.5",
            preparation: "Place 2 balloons in a 2-ounce glass jar with screw-type lid. This may be prepared several days in advance and stored at room temperature. Prepare one jar for every three panelists.",
        }],
    },
    LexiconEntry {
        key: "smoky",
        display_en: "Smoky",
        display_ko: "스모키",
        definition: "An acute, pungent aromatic that is a product of the combustion of wood, leaves, or a non-natural product.",
        references: &[
            LexiconReference {
                reference: "Benzyl disulfide",
                intensity: "Aroma: 3.5",
                preparation: "Place 0.1 gram of benzyl disulfide in a medium snifter. Cover.",
            },
            LexiconReference {
                reference: "Diamond Smoked Almonds",
                intensity: "Aroma: 6.0",
                preparation: "Place 5 almonds in a medium snifter. Cover.",
            },
            LexiconReference {
                reference: "Diamond Smoked Almonds",
                intensity: "Flavor: 5.0",
                preparation: "Place 1 tablespoon of almonds in a 3.25 ounce cup. Cover with a plastic lid.",
            },
            LexiconReference {
                reference: "Wood Ashes",
                intensity: "Aroma: 5.0",
                preparation: "Obtain ashes from burned wood (from fireplace or outdoor fire pit). Place ashes in 2-ounce glass jars with screw-on type lids. Fill jars approximately 1/3 full. This may be prepared several days in advance and stored at room temperature, tightly sealed. Prepare one jar for every three participants.",
            },
        ],
    },
    LexiconEntry {
        key: "sour aromatics",
        display_en: "Sour Aromatics",
        display_ko: "신 향미",
        definition: "An aromatic associated with the impression of a sour product.",
        references: &[LexiconReference {
            reference: "Bush's Pinto Beans (canned)",
            intensity: "Aroma: 2.0",
            preparation: "Drain beans and rinse with deionized water. Place 1 tablespoon in a medium snifter at room temperature. Cover.",
        }],
    },
    LexiconEntry {
        key: "stale",
        display_en: "Stale",
        display_ko: "묵은",
        definition: "The aromatic characterized by a lack of freshness.",
        references: &[
            LexiconReference {
                reference: "Mama Mary's Gourmet Original Pizza Crust",
                intensity: "Aroma: 4.5",
                preparation: "Serve cut a 2-inch square of crust and serve in a medium snifter. Cover.",
            },
            LexiconReference {
                reference: "Mama Mary's Gourmet Original Pizza Crust",
                intensity: "Flavor: 4.0",
                preparation: "Serve cut a 2-inch square and serve in a 3.25-ounce cup. Cover with a plastic lid.",
            },
        ],
    },
    LexiconEntry {
        key: "strawberry",
        display_en: "Strawberry",
        display_ko: "딸기",
        definition: "The somewhat sweet, slightly sour, floral, fruity, frequently winey aromatic associated with strawberry.",
        references: &[
            LexiconReference {
                reference: "Dole Whole Strawberries All Natural",
                intensity: "Aroma: 13.0",
                preparation: "Thaw strawberries in refrigerator overnight. Serve at room temperature in 3.25-ounce cup. Cover with a plastic lid.",
            },
            LexiconReference {
                reference: "Dole Whole Strawberries All Natural",
                intensity: "Flavor: 6.0",
                preparation: "Thaw strawberries in refrigerator overnight. Serve at room temperature in 3.25-ounce cup. Cover with a plastic lid.",
            },
        ],
    },
    LexiconEntry {
        key: "sweet aromatics",
        display_en: "Sweet Aromatics",
        display_ko: "달콤한 향",
        definition: "An aromatic associated with the impression of a sweet substance.",
        references: &[
            LexiconReference {
                reference: "Fisher Scientific Vanillin",
                intensity: "Aroma: 5.0",
                preparation: "Mix 0.5 grams of vanillin into 250 milliliters of water in a large snifter. Cover.",
            },
            LexiconReference {
                reference: "Fisher Scientific Vanillin",
                intensity: "Aroma: 7.0",
                preparation: "Mix 2 grams of vanillin into 250 milliliters of water in a large snifter. Cover.",
            },
            LexiconReference {
                reference: "Nabisco Lorna Doone cookies",
                intensity: "Flavor: 5.0",
                preparation: "Serve 2 cookies in a 3.25-ounce cup. Cover with a plastic lid.",
            },
        ],
    },
    LexiconEntry {
        key: "tobacco",
        display_en: "Tobacco",
        display_ko: "담배",
        definition: "The brown, slightly sweet, slightly pungent aromatic associated with cured tobacco.",
        references: &[
            LexiconReference {
                reference: "Le Nez du Café no. 33 \"pipe tobacco\"",
                intensity: "Aroma: 5.0",
                preparation: "Place 1 drop of essence on a cotton ball in a large snifter. Cover.",
            },
            LexiconReference {
                reference: "Camel cigarettes (Turkish and Domestic blend)",
                intensity: "Aroma: 7.0",
                preparation: "Break cigarette and place 0.1 grams tobacco in a medium snifter. Cover.",
            },
            LexiconReference {
                reference: "Cigar tobacco",
                intensity: "Aroma: 10.5",
                preparation: "Split cigar into a 2-ounce glass jar with screw-on type lid. Fill jars approximately 1/3 full. Prepare 1 jar for every three panelists.",
            },
            LexiconReference {
                reference: "Unscented pipe tobacco",
                intensity: "Aroma: 10.5",
                preparation: "Fill a 2-ounce glass jar with screw-on type lid approximately 1/3 full with tobacco and seal tightly. Prepare 1 jar for every three panelists.",
            },
        ],
    },
    LexiconEntry {
        key: "under ripe",
        display_en: "Under-ripe",
        display_ko: "덜 익은",
        definition: "An aromatic found in green/under-ripe fruit.",
        references: &[LexiconReference {
            reference: "Grapefruit peel",
            intensity: "Aroma: 7.5",
            preparation: "Put 0.25 grams of grapefruit peel in a medium snifter. Cover.",
        }],
    },
    LexiconEntry {
        key: "vanilla",
        display_en: "Vanilla",
        display_ko: "바닐라",
        definition: "A woody, slightly chemical aromatic associated with vanilla bean, which may include brown, beany, floral, and spicy notes.",
        references: &[
            LexiconReference {
                reference: "Le Nez du Café no. 10 \"vanilla\"",
                intensity: "Aroma: 2.5",
                preparation: "Place 2 drops of Le Nez du Café essence on a cotton ball in a large snifter. Cover.",
            },
            LexiconReference {
                reference: "Spice Islands Bourbon Vanilla Bean",
                intensity: "Aroma: 5.5",
                preparation: "Place 0.5 gram chopped vanilla beans in a medium snifter. Cover.",
            },
            LexiconReference {
                reference: "McCormick Pure Vanilla Extract, in whole milk",
                intensity: "Flavor: 3.0",
                preparation: "Stir 1/8 teaspoon of vanilla extract into ½ cup of whole milk. Serve in a 1-ounce cup. Cover with a plastic lid.",
            },
        ],
    },
    LexiconEntry {
        key: "vanillin",
        display_en: "Vanillin",
        display_ko: "바닐린",
        definition: "An extremely sweet, non-natural aromatic associated with vanilla, cotton candy, and marshmallows.",
        references: &[
            LexiconReference {
                reference: "Fisher Scientific Vanillin",
                intensity: "Aroma: 6.0",
                preparation: "Mix 2 grams vanillin powder into 250 milliliters of water. Place in a large snifter. Cover.",
            },
            LexiconReference {
                reference: "FlavorActiV \"vanilla\" (vanillin)",
                intensity: "*",
                preparation: "Prepare according to FlavorActiV package instructions.",
            },
        ],
    },
    LexiconEntry {
        key: "vegetative",
        display_en: "Vegetative",
        display_ko: "채소 같은",
        definition: "Sharp, slightly pungent aromatic associated with green plant or vegetable matter such as parsley, spinach, or peapod.",
        references: &[LexiconReference {
            reference: "Cut Asparagus Spears (canned)",
            intensity: "Flavor: 6.0",
            preparation: "Drain liquid from can, saving vegetable water. Place approximately 3 pieces of asparagus and 1 tablespoon of liquid into 1-ounce cups. Cover with a plastic lid. This may be prepared 24 hours in advance and refrigerated. Bring to room temperature for serving.",
        }],
    },
    LexiconEntry {
        key: "whiskey",
        display_en: "Whiskey",
        display_ko: "위스키",
        definition: "The aromatic associated with distilled products from fermented grain mash.",
        references: &[LexiconReference {
            reference: "Jack Daniel's Tennessee Whiskey Old No. 7",
            intensity: "Aroma: 5.5",
            preparation: "Serve ½ cup whiskey in a large snifter. Cover.",
        }],
    },
    LexiconEntry {
        key: "winey",
        display_en: "Winey",
        display_ko: "와이니",
        definition: "The sharp, pungent, somewhat fruity, alcohol-like aromatic associated with wine.",
        references: &[LexiconReference {
            reference: "Yellow Tail Cabernet Sauvignon",
            intensity: "Aroma: 10.0",
            preparation: "Serve ½ cup of wine in a large snifter. Cover.",
        }],
    },
    LexiconEntry {
        key: "woody",
        display_en: "Woody",
        display_ko: "우디",
        definition: "The sweet, brown, musty, dark aromatic associated with a bark of a tree.",
        references: &[
            LexiconReference {
                reference: "Diamond Shelled Walnuts",
                intensity: "Aroma: 4.0",
                preparation: "Chop walnuts. Place 1 tablespoon of chopped walnuts in a medium snifter. Cover.",
            },
            LexiconReference {
                reference: "Diamond Shelled Walnuts",
                intensity: "Flavor: 4.0",
                preparation: "Serve walnuts in a 1-ounce cup. Cover with a plastic lid.",
            },
            LexiconReference {
                reference: "Popsicle sticks",
                intensity: "Aroma: 7.5",
                preparation: "Break popsicle sticks to fit in sample cups of any size. Cover with a plastic lid. This may be prepared in advance.",
            },
        ],
    },
];

/// Normalizes an English flavor label into a canonical lookup key.
pub fn normalize_lexicon_key(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut prev_space = true;
    for ch in raw.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            prev_space = false;
        } else if !prev_space {
            out.push(' ');
            prev_space = true;
        }
    }
    out.trim_end().to_string()
}

/// Looks up a flavor descriptor in the official WCR Sensory Lexicon v2.0.
pub fn lookup_lexicon(en_name: &str) -> Option<&'static LexiconEntry> {
    let key = normalize_lexicon_key(en_name);
    LEXICON_ENTRIES.iter().find(|e| e.key == key)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rose_matches_official_wcr_lexicon_verbatim() {
        let rose = lookup_lexicon("ROSE").expect("rose entry");
        assert_eq!(
            rose.definition,
            "A sweet, soft, slightly musty/dusty floral fragrance associated with fresh or dried roses."
        );
        assert_eq!(rose.references.len(), 1);
        assert_eq!(rose.references[0].reference, "Rose water");
        assert_eq!(rose.references[0].intensity, "Aroma: 5.0");
        assert_eq!(
            rose.references[0].preparation,
            "Place 2 drops of rose water on a cotton ball in a medium snifter. Cover."
        );
    }
}
