//! Interactive coffee varieties catalog and genetic lineage overview based on
//! the World Coffee Research (WCR) Coffee Varieties Catalog:
//! https://varieties.worldcoffeeresearch.org/

use leptos::prelude::*;

use crate::api::open_external_url;

const WCR_HOME_URL: &str = "https://varieties.worldcoffeeresearch.org/";
const WCR_ARABICA_URL: &str = "https://varieties.worldcoffeeresearch.org/arabica/varieties";
const WCR_ROBUSTA_URL: &str = "https://varieties.worldcoffeeresearch.org/robusta/varieties";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SpeciesFilter {
    All,
    Arabica,
    Robusta,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum VarietySpecies {
    Arabica,
    Robusta,
}

impl VarietySpecies {
    const fn label_ko(self) -> &'static str {
        match self {
            Self::Arabica => "아라비카 (C. arabica)",
            Self::Robusta => "로부스타 (C. canephora)",
        }
    }

    const fn catalog_url(self) -> &'static str {
        match self {
            Self::Arabica => WCR_ARABICA_URL,
            Self::Robusta => WCR_ROBUSTA_URL,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum GeneticGroup {
    Typica,
    Bourbon,
    BourbonTypica,
    EthiopianLandrace,
    F1Hybrid,
    Sarchimor,
    Catimor,
    IntrogressedArabica,
    RobustaCongensis,
    Congo,
    CongoGuinea,
    Guinea,
    Uganda,
}

impl GeneticGroup {
    const fn all() -> [Self; 13] {
        [
            Self::Typica,
            Self::Bourbon,
            Self::BourbonTypica,
            Self::EthiopianLandrace,
            Self::F1Hybrid,
            Self::Sarchimor,
            Self::Catimor,
            Self::IntrogressedArabica,
            Self::RobustaCongensis,
            Self::Congo,
            Self::CongoGuinea,
            Self::Guinea,
            Self::Uganda,
        ]
    }

    const fn species(self) -> VarietySpecies {
        match self {
            Self::Typica
            | Self::Bourbon
            | Self::BourbonTypica
            | Self::EthiopianLandrace
            | Self::F1Hybrid
            | Self::Sarchimor
            | Self::Catimor
            | Self::IntrogressedArabica => VarietySpecies::Arabica,
            Self::RobustaCongensis
            | Self::Congo
            | Self::CongoGuinea
            | Self::Guinea
            | Self::Uganda => VarietySpecies::Robusta,
        }
    }

    const fn label_ko(self) -> &'static str {
        match self {
            Self::Typica => "티피카 (Typica)",
            Self::Bourbon => "버번 (Bourbon)",
            Self::BourbonTypica => "버번-티피카 교배군",
            Self::EthiopianLandrace => "에티오피아 재래종",
            Self::F1Hybrid => "F1 하이브리드",
            Self::Sarchimor => "사르치모르 (Sarchimor)",
            Self::Catimor => "카티모르 (Catimor)",
            Self::IntrogressedArabica => "기타 교배 아라비카",
            Self::RobustaCongensis => "콘젠시스 교배 로부스타",
            Self::Congo => "콩고 (Congo)",
            Self::CongoGuinea => "콩고 × 기니",
            Self::Guinea => "기니 (Guinea)",
            Self::Uganda => "우간다 (Uganda)",
        }
    }

    const fn color(self) -> &'static str {
        match self {
            Self::Typica => "#b0844e",
            Self::Bourbon => "#e59d34",
            Self::BourbonTypica => "#d48b3b",
            Self::EthiopianLandrace => "#43b56c",
            Self::F1Hybrid => "#e14a56",
            Self::Sarchimor => "#3464b8",
            Self::Catimor => "#78c342",
            Self::IntrogressedArabica => "#808080",
            Self::RobustaCongensis => "#8a5a9f",
            Self::Congo => "#1d8db2",
            Self::CongoGuinea => "#2bb5ab",
            Self::Guinea => "#e5936a",
            Self::Uganda => "#d3669c",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct CoffeeVariety {
    name: &'static str,
    name_ko: &'static str,
    group: GeneticGroup,
    /// Verified canonical slug under `https://varieties.worldcoffeeresearch.org/varieties/<slug>`.
    /// `None` for lineage-diagram breeding accessions without an individual WCR profile page.
    wcr_slug: Option<&'static str>,
    lineage: &'static str,
    summary: &'static str,
}

impl CoffeeVariety {
    fn target_url(&self) -> String {
        match self.wcr_slug {
            Some(slug) => format!("https://varieties.worldcoffeeresearch.org/varieties/{slug}"),
            None => self.group.species().catalog_url().to_string(),
        }
    }

    const fn has_detail_page(&self) -> bool {
        self.wcr_slug.is_some()
    }
}

const VARIETIES: &[CoffeeVariety] = &[
    // Typica group
    CoffeeVariety {
        name: "Typica",
        name_ko: "티피카",
        group: GeneticGroup::Typica,
        wcr_slug: Some("typica"),
        lineage: "C. arabica (Yemen → Java → Americas)",
        summary: "에티오피아·예멘 기원의 고전 아라비카 원종으로 깔끔하고 단맛이 뛰어난 컵 프로파일을 지님.",
    },
    CoffeeVariety {
        name: "SL14",
        name_ko: "SL14",
        group: GeneticGroup::Typica,
        wcr_slug: Some("sl14"),
        lineage: "Scott Labs selection (Typica lineage)",
        summary: "케냐 스콧 연구소 선발 품종. 가뭄 저항성이 비교적 우수함.",
    },
    CoffeeVariety {
        name: "SL34",
        name_ko: "SL34",
        group: GeneticGroup::Typica,
        wcr_slug: Some("sl34"),
        lineage: "Scott Labs selection (French Mission / Bourbon-Typica)",
        summary: "케냐 대표 품종. 풍부한 바디감과 선명하고 복합적인 산미.",
    },
    CoffeeVariety {
        name: "Pache",
        name_ko: "파체",
        group: GeneticGroup::Typica,
        wcr_slug: Some("pache"),
        lineage: "Typica mutation (Guatemala)",
        summary: "과테말라에서 발견된 티피카의 왜성 돌연변이.",
    },
    CoffeeVariety {
        name: "Nyasaland",
        name_ko: "니아살랜드",
        group: GeneticGroup::Typica,
        wcr_slug: Some("nyasaland"),
        lineage: "Typica lineage (Bugisu local, Uganda/Malawi)",
        summary: "동아프리카로 전파된 초기 티피카 계통 품종.",
    },
    CoffeeVariety {
        name: "Mibirizi",
        name_ko: "미비리지",
        group: GeneticGroup::Typica,
        wcr_slug: Some("mibirizi"),
        lineage: "Typica lineage (Rwanda)",
        summary: "르완다·부룬디 고지대에서 재배되는 전통 티피카 계통.",
    },
    CoffeeVariety {
        name: "Pop3303/21",
        name_ko: "팝3303/21",
        group: GeneticGroup::Typica,
        wcr_slug: Some("pop3303"),
        lineage: "Typica-related selection",
        summary: "WCR 아라비카 카탈로그에 수록된 티피카 계통 선발종.",
    },
    CoffeeVariety {
        name: "Harar Rwanda",
        name_ko: "하라르 르완다",
        group: GeneticGroup::Typica,
        wcr_slug: Some("harar-rwanda"),
        lineage: "Ethiopian/Typica introduction (Rwanda)",
        summary: "르완다에서 재배되는 하라르 계통 아라비카.",
    },
    CoffeeVariety {
        name: "Caripe",
        name_ko: "카리페",
        group: GeneticGroup::Typica,
        wcr_slug: Some("caripe"),
        lineage: "Typica lineage (Venezuela)",
        summary: "베네수엘라에서 알려진 크리올로/티피카 계열 품종.",
    },
    CoffeeVariety {
        name: "Maragogipe",
        name_ko: "마라고지페",
        group: GeneticGroup::Typica,
        wcr_slug: Some("maragogipe"),
        lineage: "Typica mutation (Brazil)",
        summary: "‘코끼리 콩’으로 불리는 초대형 원두를 맺는 티피카 돌연변이.",
    },
    // Bourbon group
    CoffeeVariety {
        name: "Bourbon",
        name_ko: "버번",
        group: GeneticGroup::Bourbon,
        wcr_slug: Some("bourbon"),
        lineage: "Yemen → Bourbon Island (La Réunion)",
        summary: "티피카와 함께 아라비카의 양대 뿌리. 달콤하고 균형 잡힌 캐러멜·과일 뉘앙스.",
    },
    CoffeeVariety {
        name: "Caturra",
        name_ko: "카투라",
        group: GeneticGroup::Bourbon,
        wcr_slug: Some("caturra"),
        lineage: "Natural dwarf mutation of Bourbon (Brazil)",
        summary: "버번의 왜성 돌연변이로 밀식 재배에 유리하며 밝은 산미를 보임.",
    },
    CoffeeVariety {
        name: "Pacas",
        name_ko: "파카스",
        group: GeneticGroup::Bourbon,
        wcr_slug: Some("pacas"),
        lineage: "Natural dwarf mutation of Bourbon (El Salvador)",
        summary: "엘살바도르에서 발견된 버번 왜성 변이종. 파카마라의 모본.",
    },
    CoffeeVariety {
        name: "Tekisic",
        name_ko: "테키식",
        group: GeneticGroup::Bourbon,
        wcr_slug: Some("tekisic"),
        lineage: "Improved Bourbon selection (El Salvador)",
        summary: "엘살바도르에서 개량된 버번 계통으로 뛰어난 단맛이 특징.",
    },
    CoffeeVariety {
        name: "Venecia",
        name_ko: "베네시아",
        group: GeneticGroup::Bourbon,
        wcr_slug: Some("venecia"),
        lineage: "Caturra/Bourbon selection (Costa Rica)",
        summary: "코스타리카에서 선발된 버번 계통 왜성 품종.",
    },
    CoffeeVariety {
        name: "Villa Sarchi",
        name_ko: "빌라 사르치",
        group: GeneticGroup::Bourbon,
        wcr_slug: Some("villa-sarchi"),
        lineage: "Natural dwarf mutation of Bourbon (Costa Rica)",
        summary: "강풍과 고지대에 강한 코스타리카 버번 왜성 변이. 사르치모르의 모본.",
    },
    CoffeeVariety {
        name: "Bourbon Mayaguez 139",
        name_ko: "버번 마야구에즈 139",
        group: GeneticGroup::Bourbon,
        wcr_slug: Some("bourbon-mayaguez-139"),
        lineage: "Bourbon selection (BM139)",
        summary: "버번 집단에서 선발된 동아프리카·중미 계통(BM139).",
    },
    CoffeeVariety {
        name: "Bourbon Mayaguez 71",
        name_ko: "버번 마야구에즈 71",
        group: GeneticGroup::Bourbon,
        wcr_slug: Some("bourbon-mayaguez-71"),
        lineage: "Bourbon selection (BM71)",
        summary: "버번 집단에서 선발된 계통(BM71).",
    },
    CoffeeVariety {
        name: "KP423",
        name_ko: "KP423",
        group: GeneticGroup::Bourbon,
        wcr_slug: Some("kp423"),
        lineage: "Kent / Bourbon selection (Tanzania)",
        summary: "탄자니아에서 선발된 버번·켄트 계열 품종.",
    },
    CoffeeVariety {
        name: "SL28",
        name_ko: "SL28",
        group: GeneticGroup::Bourbon,
        wcr_slug: Some("sl28"),
        lineage: "Scott Labs selection (Bourbon lineage, Kenya)",
        summary: "케냐 대표 스페셜티 품종. 강렬한 블랙커런트·베리 산미와 긴 단맛.",
    },
    CoffeeVariety {
        name: "K7",
        name_ko: "K7",
        group: GeneticGroup::Bourbon,
        wcr_slug: Some("k7"),
        lineage: "French Mission Bourbon selection (Kenya)",
        summary: "케냐 저~중고도에서 재배되는 프렌치 미션 버번 선발종.",
    },
    CoffeeVariety {
        name: "French Mission",
        name_ko: "프렌치 미션",
        group: GeneticGroup::Bourbon,
        wcr_slug: None,
        lineage: "Bourbon introduced to East Africa by missionaries",
        summary: "선교사들이 동아프리카에 도입한 초기 버번 계통.",
    },
    CoffeeVariety {
        name: "Jackson 2/1257",
        name_ko: "잭슨 2/1257",
        group: GeneticGroup::Bourbon,
        wcr_slug: Some("jackson-2-1257"),
        lineage: "Bourbon lineage (Burundi / Rwanda)",
        summary: "부룬디·르완다에서 널리 재배되는 버번 계열 선발종.",
    },
    CoffeeVariety {
        name: "Batian",
        name_ko: "바티안",
        group: GeneticGroup::Bourbon,
        wcr_slug: Some("batian"),
        lineage: "Backcross of SL28/SL34 & Ruiru 11 lineage (Kenya)",
        summary: "케냐에서 개발된 교목성 병해 저항성 스페셜티 품종.",
    },
    CoffeeVariety {
        name: "Ruiru 11",
        name_ko: "루이루 11",
        group: GeneticGroup::Bourbon,
        wcr_slug: Some("ruiru-11"),
        lineage: "F1 Hybrid (Catimor × SL28/Rume Sudan/K7, Kenya)",
        summary: "케냐 Ruiru 연구소에서 개발된 CBD·녹병 저항성 왜성 하이브리드.",
    },
    // Bourbon-Typica Group
    CoffeeVariety {
        name: "Mundo Novo",
        name_ko: "문도 노보",
        group: GeneticGroup::BourbonTypica,
        wcr_slug: Some("mundo-novo"),
        lineage: "Natural cross: Typica × Bourbon (Brazil)",
        summary: "브라질에서 발견된 티피카×버번 자연 교잡종으로 수확량과 활력이 뛰어남.",
    },
    CoffeeVariety {
        name: "Catuai",
        name_ko: "카투아이",
        group: GeneticGroup::BourbonTypica,
        wcr_slug: Some("catuai"),
        lineage: "Caturra × Mundo Novo (Brazil)",
        summary: "카투라와 문도 노보의 인공 교배종. 균형 잡힌 단맛과 우수한 내풍성.",
    },
    CoffeeVariety {
        name: "Pacamara",
        name_ko: "파카마라",
        group: GeneticGroup::BourbonTypica,
        wcr_slug: Some("pacamara"),
        lineage: "Pacas × Maragogipe (El Salvador)",
        summary: "파카스와 마라고지페의 교배종. 큰 원두 크기와 화사하고 복합적인 향미.",
    },
    CoffeeVariety {
        name: "RAB C15",
        name_ko: "RAB C15",
        group: GeneticGroup::BourbonTypica,
        wcr_slug: Some("rab-c15"),
        lineage: "Bourbon-Typica cross (Rwanda)",
        summary: "르완다 농업청(RAB)에서 육성한 계통.",
    },
    // Ethiopian Landrace
    CoffeeVariety {
        name: "Geisha (Panama)",
        name_ko: "게이샤 (파나마)",
        group: GeneticGroup::EthiopianLandrace,
        wcr_slug: Some("geisha-panama"),
        lineage: "Ethiopian forest (Gesha) → CATIE T2722 → Panama",
        summary: "자스민·베르가못·복숭아 등 강렬한 플로럴·과일 향미로 세계적으로 유명한 품종.",
    },
    CoffeeVariety {
        name: "Java",
        name_ko: "자바",
        group: GeneticGroup::EthiopianLandrace,
        wcr_slug: Some("java"),
        lineage: "Ethiopian landrace (Abyssinia selection)",
        summary: "유전적으로 에티오피아 재래종 계열에 속하며 맑고 향긋한 향미를 보임.",
    },
    CoffeeVariety {
        name: "Rume Sudan",
        name_ko: "루메 수단",
        group: GeneticGroup::EthiopianLandrace,
        wcr_slug: None,
        lineage: "Wild landrace (Boma Plateau, South Sudan)",
        summary: "남수단 야생 계통으로 CBD 저항성과 독특한 향미 유전자원으로 중요함.",
    },
    CoffeeVariety {
        name: "ET01",
        name_ko: "ET01",
        group: GeneticGroup::EthiopianLandrace,
        wcr_slug: None,
        lineage: "Ethiopian landrace accession (WCR diagram)",
        summary: "WCR 유전 계통도의 에티오피아 재래종 모본. 문도 마야(EC16) 등의 교배 모본.",
    },
    CoffeeVariety {
        name: "ET06",
        name_ko: "ET06",
        group: GeneticGroup::EthiopianLandrace,
        wcr_slug: None,
        lineage: "Ethiopian landrace accession (WCR diagram)",
        summary: "WCR 유전 계통도의 에티오피아 재래종 모본. 나야리타(EC19) 등의 교배 모본.",
    },
    CoffeeVariety {
        name: "ET25",
        name_ko: "ET25",
        group: GeneticGroup::EthiopianLandrace,
        wcr_slug: None,
        lineage: "Ethiopian landrace accession (WCR diagram)",
        summary: "WCR 유전 계통도의 에티오피아 재래종 육종 모본.",
    },
    CoffeeVariety {
        name: "ET26",
        name_ko: "ET26",
        group: GeneticGroup::EthiopianLandrace,
        wcr_slug: None,
        lineage: "Ethiopian landrace accession (WCR diagram)",
        summary: "WCR 유전 계통도의 에티오피아 재래종 육종 모본.",
    },
    CoffeeVariety {
        name: "ET41",
        name_ko: "ET41",
        group: GeneticGroup::EthiopianLandrace,
        wcr_slug: None,
        lineage: "Ethiopian landrace accession (WCR diagram)",
        summary: "WCR 유전 계통도의 에티오피아 재래종 육종 모본.",
    },
    CoffeeVariety {
        name: "ET53",
        name_ko: "ET53",
        group: GeneticGroup::EthiopianLandrace,
        wcr_slug: None,
        lineage: "Ethiopian landrace accession (WCR diagram)",
        summary: "WCR 유전 계통도의 에티오피아 재래종 모본. 에바루나(EC18) 등의 교배 모본.",
    },
    // F1 Hybrids
    CoffeeVariety {
        name: "Centroamericano",
        name_ko: "센트로아메리카노 (H1)",
        group: GeneticGroup::F1Hybrid,
        wcr_slug: Some("centroamericano"),
        lineage: "F1 Hybrid: T5296 (Sarchimor) × Rume Sudan",
        summary: "높은 수확량, 녹병 저항성, 고지대 우수 컵 퀄리티를 겸비한 대표 F1 하이브리드.",
    },
    CoffeeVariety {
        name: "Milenio",
        name_ko: "밀레니오 (H10)",
        group: GeneticGroup::F1Hybrid,
        wcr_slug: Some("milenio"),
        lineage: "F1 Hybrid: T5296 × Rume Sudan",
        summary: "녹병 저항성과 우수한 생산성을 가진 F1 하이브리드.",
    },
    CoffeeVariety {
        name: "Mundo Maya",
        name_ko: "문도 마야 (EC16)",
        group: GeneticGroup::F1Hybrid,
        wcr_slug: Some("mundo-maya"),
        lineage: "F1 Hybrid: T5296 × ET01",
        summary: "높은 수확량과 균형 잡힌 컵 프로파일의 F1 하이브리드.",
    },
    CoffeeVariety {
        name: "Evaluna",
        name_ko: "에바루나 (EC18)",
        group: GeneticGroup::F1Hybrid,
        wcr_slug: Some("evaluna"),
        lineage: "F1 Hybrid: T5296 × ET53",
        summary: "중미 지역 적응성과 병해 저항성이 뛰어난 F1 하이브리드.",
    },
    CoffeeVariety {
        name: "Nayarita",
        name_ko: "나야리타 (EC19)",
        group: GeneticGroup::F1Hybrid,
        wcr_slug: Some("nayarita"),
        lineage: "F1 Hybrid: T5296 × ET06",
        summary: "에티오피아 계통 교배로 향미와 저항성을 결합한 F1 하이브리드.",
    },
    CoffeeVariety {
        name: "Starmaya",
        name_ko: "스타마야",
        group: GeneticGroup::F1Hybrid,
        wcr_slug: Some("starmaya"),
        lineage: "F1 Hybrid (seed-propagated via male-sterile CIR-SM01 × Marsellesa)",
        summary: "종자 번식이 가능한 F1 하이브리드로 생산성과 녹병 저항성이 높음.",
    },
    CoffeeVariety {
        name: "Esperanza",
        name_ko: "에스페란자 (L4A5)",
        group: GeneticGroup::F1Hybrid,
        wcr_slug: Some("esperanza"),
        lineage: "F1 Hybrid: Sarchimor × Ethiopian accession",
        summary: "고수확 및 녹병 저항성 F1 하이브리드.",
    },
    CoffeeVariety {
        name: "Casiopea",
        name_ko: "카시오페아",
        group: GeneticGroup::F1Hybrid,
        wcr_slug: Some("casiopea"),
        lineage: "F1 Hybrid: Caturra × ET59",
        summary: "스페셜티 향미 잠재력이 뛰어난 고지대용 F1 하이브리드.",
    },
    CoffeeVariety {
        name: "H3",
        name_ko: "H3",
        group: GeneticGroup::F1Hybrid,
        wcr_slug: Some("h3"),
        lineage: "F1 Hybrid: Caturra × ET531",
        summary: "뛰어난 컵 퀄리티로 주목받는 F1 하이브리드.",
    },
    // Sarchimor
    CoffeeVariety {
        name: "Parainema",
        name_ko: "파라이네마",
        group: GeneticGroup::Sarchimor,
        wcr_slug: Some("parainema"),
        lineage: "Sarchimor (Timor Hybrid 832/2 × Villa Sarchi, Honduras)",
        summary: "온두라스 IHCAFE 선발종. 녹병·선충 저항성과 밝은 산미.",
    },
    CoffeeVariety {
        name: "Cuscatleco",
        name_ko: "쿠스카틀레코",
        group: GeneticGroup::Sarchimor,
        wcr_slug: Some("cuscatleco"),
        lineage: "Sarchimor (T5296 selection, El Salvador)",
        summary: "엘살바도르에서 육성된 사르치모르 계열 내병성 품종.",
    },
    CoffeeVariety {
        name: "Marsellesa",
        name_ko: "마르셀레사",
        group: GeneticGroup::Sarchimor,
        wcr_slug: Some("marsellesa"),
        lineage: "Sarchimor (Timor Hybrid 832/2 × Villa Sarchi, Nicaragua)",
        summary: "니카라과 개발 사르치모르 품종. 중고도 적응력과 깔끔한 산미.",
    },
    CoffeeVariety {
        name: "Obata (Red)",
        name_ko: "오바타 레드",
        group: GeneticGroup::Sarchimor,
        wcr_slug: Some("obata-red"),
        lineage: "Sarchimor (Villa Sarchi × Timor Hybrid, Brazil)",
        summary: "브라질 IAC 선발 내병성 품종. 큰 원두와 높은 생산성.",
    },
    CoffeeVariety {
        name: "Monte Claro",
        name_ko: "몬테 클라로",
        group: GeneticGroup::Sarchimor,
        wcr_slug: Some("monte-claro"),
        lineage: "Sarchimor group",
        summary: "병해 저항성과 안정적인 생산성을 보이는 사르치모르 계통.",
    },
    CoffeeVariety {
        name: "Limani",
        name_ko: "리마니",
        group: GeneticGroup::Sarchimor,
        wcr_slug: Some("limani"),
        lineage: "Sarchimor (T5296 selection, Puerto Rico)",
        summary: "푸에르토리코 선발 사르치모르 내병성 품종.",
    },
    CoffeeVariety {
        name: "IAPAR 59",
        name_ko: "IAPAR 59",
        group: GeneticGroup::Sarchimor,
        wcr_slug: Some("iapar-59"),
        lineage: "Sarchimor (Villa Sarchi × Timor Hybrid 832/2, Brazil)",
        summary: "브라질 파라나주에서 개발된 고수확 왜성 사르치모르.",
    },
    CoffeeVariety {
        name: "T5296",
        name_ko: "T5296",
        group: GeneticGroup::Sarchimor,
        wcr_slug: Some("t5296"),
        lineage: "Sarchimor core breeding line (Villa Sarchi × HDT 832/2)",
        summary: "다수 F1 하이브리드와 사르치모르 품종의 핵심 모본.",
    },
    // Catimor Group
    CoffeeVariety {
        name: "IHCAFE 90",
        name_ko: "IHCAFE 90",
        group: GeneticGroup::Catimor,
        wcr_slug: Some("ihcafe-90"),
        lineage: "Catimor (Timor Hybrid 832/1 × Caturra, Honduras)",
        summary: "온두라스에서 널리 재배되는 내병성 카티모르 품종.",
    },
    CoffeeVariety {
        name: "T8667",
        name_ko: "T8667",
        group: GeneticGroup::Catimor,
        wcr_slug: Some("t8667"),
        lineage: "Catimor selection (CATIE)",
        summary: "중미 카티모르 선발 라인.",
    },
    CoffeeVariety {
        name: "Fronton",
        name_ko: "프론톤",
        group: GeneticGroup::Catimor,
        wcr_slug: Some("fronton"),
        lineage: "Catimor selection (Puerto Rico)",
        summary: "녹병 저항성이 높은 카티모르 계통.",
    },
    CoffeeVariety {
        name: "Lempira",
        name_ko: "렘피라",
        group: GeneticGroup::Catimor,
        wcr_slug: Some("lempira"),
        lineage: "Catimor (Timor Hybrid × Caturra, Honduras)",
        summary: "따뜻한 기후와 산성 토양에 잘 적응하는 고수확 카티모르.",
    },
    CoffeeVariety {
        name: "Catisic",
        name_ko: "카티식",
        group: GeneticGroup::Catimor,
        wcr_slug: Some("catisic"),
        lineage: "Catimor (El Salvador)",
        summary: "엘살바도르에서 보급된 내병성 카티모르.",
    },
    CoffeeVariety {
        name: "Oro Azteca",
        name_ko: "오로 아즈테카",
        group: GeneticGroup::Catimor,
        wcr_slug: Some("oro-azteca"),
        lineage: "Catimor (Mexico)",
        summary: "멕시코 INIFAP에서 선발한 왜성 녹병 저항성 카티모르.",
    },
    CoffeeVariety {
        name: "Costa Rica 95",
        name_ko: "코스타리카 95",
        group: GeneticGroup::Catimor,
        wcr_slug: Some("costa-rica-95"),
        lineage: "Catimor (Costa Rica)",
        summary: "중·저고도 고온 환경에 강한 카티모르 대표 품종.",
    },
    CoffeeVariety {
        name: "Catimor 129",
        name_ko: "카티모르 129",
        group: GeneticGroup::Catimor,
        wcr_slug: Some("catimor-129"),
        lineage: "Catimor (Portugal CIFC selection)",
        summary: "아프리카와 중미에서 광범위하게 재배되는 고전 카티모르.",
    },
    CoffeeVariety {
        name: "T5175",
        name_ko: "T5175",
        group: GeneticGroup::Catimor,
        wcr_slug: Some("t5175"),
        lineage: "Catimor (CATIE, Costa Rica)",
        summary: "카티모르 육종 핵심 계통.",
    },
    CoffeeVariety {
        name: "Anacafe 14",
        name_ko: "아나카페 14",
        group: GeneticGroup::Catimor,
        wcr_slug: Some("anacafe-14"),
        lineage: "Catimor × Pacamara (Guatemala)",
        summary: "과테말라 아나카페 육성 품종. 높은 수확량과 병해 저항성.",
    },
    // Introgressed / Other Arabica
    CoffeeVariety {
        name: "Timor Hybrid",
        name_ko: "티모르 하이브리드 (HDT)",
        group: GeneticGroup::IntrogressedArabica,
        wcr_slug: None,
        lineage: "Natural cross: C. arabica × C. canephora (Timor)",
        summary: "사르치모르·카티모르 등 현대 녹병 저항성 품종의 유전적 시초.",
    },
    CoffeeVariety {
        name: "Arabusta",
        name_ko: "아라부스타",
        group: GeneticGroup::IntrogressedArabica,
        wcr_slug: None,
        lineage: "C. arabica × autotetraploid C. canephora",
        summary: "아라비카와 로부스타의 인공 종간 교잡종.",
    },
    CoffeeVariety {
        name: "Naryelis",
        name_ko: "나리엘리스",
        group: GeneticGroup::IntrogressedArabica,
        wcr_slug: None,
        lineage: "Introgressed lineage in WCR chart",
        summary: "WCR 계통도에서 티모르 하이브리드 인근에 위치한 계통.",
    },
    // Robusta Introgressed w/ Congensis
    CoffeeVariety {
        name: "Sln.1R",
        name_ko: "Sln.1R (CxR)",
        group: GeneticGroup::RobustaCongensis,
        wcr_slug: Some("sln-1-r"),
        lineage: "C. congensis × C. canephora (India)",
        summary: "인도에서 육성된 콘젠시스 교배 로부스타(CxR).",
    },
    CoffeeVariety {
        name: "Sln.2R",
        name_ko: "Sln.2R (CxR)",
        group: GeneticGroup::RobustaCongensis,
        wcr_slug: Some("sln-2-r"),
        lineage: "Balehonnur Robusta / CxR (India)",
        summary: "인도 발레호누르 선발 로부스타 계통.",
    },
    CoffeeVariety {
        name: "Sln.3R",
        name_ko: "Sln.3R (CxR)",
        group: GeneticGroup::RobustaCongensis,
        wcr_slug: Some("sln-3-r"),
        lineage: "C. congensis × C. canephora (India)",
        summary: "향미와 내병성을 개선한 인도 CxR 교배 로부스타.",
    },
    CoffeeVariety {
        name: "BP 534",
        name_ko: "BP 534",
        group: GeneticGroup::RobustaCongensis,
        wcr_slug: Some("bp-534"),
        lineage: "Indonesian Coffee and Cocoa Research Institute",
        summary: "인도네시아 대표 로부스타 클론(BP 534).",
    },
    CoffeeVariety {
        name: "BP 936",
        name_ko: "BP 936",
        group: GeneticGroup::RobustaCongensis,
        wcr_slug: Some("bp-936"),
        lineage: "Indonesian Coffee and Cocoa Research Institute",
        summary: "인도네시아 대표 로부스타 클론(BP 936).",
    },
    CoffeeVariety {
        name: "BP 939",
        name_ko: "BP 939",
        group: GeneticGroup::RobustaCongensis,
        wcr_slug: Some("bp-939"),
        lineage: "Indonesian Coffee and Cocoa Research Institute",
        summary: "인도네시아 대표 로부스타 클론(BP 939).",
    },
    CoffeeVariety {
        name: "BP 42",
        name_ko: "BP 42",
        group: GeneticGroup::RobustaCongensis,
        wcr_slug: None,
        lineage: "Indonesian Robusta accession (WCR diagram)",
        summary: "WCR 유전 계통도의 인도네시아 로부스타 계통(BP 42).",
    },
    CoffeeVariety {
        name: "SA 164-11",
        name_ko: "SA 164-11",
        group: GeneticGroup::RobustaCongensis,
        wcr_slug: None,
        lineage: "Robusta introgressed accession (WCR diagram)",
        summary: "WCR 유전 계통도의 콘젠시스 교배 로부스타 계통.",
    },
    // Congo group
    CoffeeVariety {
        name: "INIFAP 95-9",
        name_ko: "INIFAP 95-9",
        group: GeneticGroup::Congo,
        wcr_slug: Some("inifap-95-9"),
        lineage: "C. canephora Congo group (Mexico)",
        summary: "멕시코 INIFAP 선발 로부스타 클론(Clon Romex 51).",
    },
    CoffeeVariety {
        name: "INIFAP 97-14",
        name_ko: "INIFAP 97-14",
        group: GeneticGroup::Congo,
        wcr_slug: Some("inifap-97-14"),
        lineage: "C. canephora Congo group (Mexico)",
        summary: "멕시코 INIFAP 선발 로부스타 클론(Clon 14).",
    },
    CoffeeVariety {
        name: "INIFAP 00-28",
        name_ko: "INIFAP 00-28",
        group: GeneticGroup::Congo,
        wcr_slug: Some("inifap-00-28"),
        lineage: "C. canephora Congo group (Mexico)",
        summary: "멕시코 INIFAP 선발 로부스타 클론(Clon 28).",
    },
    CoffeeVariety {
        name: "TR4",
        name_ko: "TR4",
        group: GeneticGroup::Congo,
        wcr_slug: Some("tr4"),
        lineage: "C. canephora Congo group (Vietnam)",
        summary: "베트남 선발 고수확 로부스타 클론(TR4).",
    },
    CoffeeVariety {
        name: "TR9",
        name_ko: "TR9",
        group: GeneticGroup::Congo,
        wcr_slug: Some("tr9"),
        lineage: "C. canephora Congo group (Vietnam)",
        summary: "베트남 선발 고수확 로부스타 클론(TR9).",
    },
    CoffeeVariety {
        name: "TR11",
        name_ko: "TR11",
        group: GeneticGroup::Congo,
        wcr_slug: Some("tr11"),
        lineage: "C. canephora Congo group (Vietnam)",
        summary: "베트남 선발 고수확 로부스타 클론(TR11).",
    },
    CoffeeVariety {
        name: "TRS1",
        name_ko: "TRS1",
        group: GeneticGroup::Congo,
        wcr_slug: Some("trs1"),
        lineage: "C. canephora Congo group (Vietnam)",
        summary: "베트남 선발 로부스타 클론(TRS1).",
    },
    CoffeeVariety {
        name: "SA 237",
        name_ko: "SA 237",
        group: GeneticGroup::Congo,
        wcr_slug: Some("sa-237"),
        lineage: "C. canephora Congo group",
        summary: "콩고 유전 그룹 로부스타 클론.",
    },
    CoffeeVariety {
        name: "Xanh lun",
        name_ko: "산룬 (TS5)",
        group: GeneticGroup::Congo,
        wcr_slug: Some("xanh-lun"),
        lineage: "C. canephora Congo group (Vietnam)",
        summary: "베트남 대표 왜성 로부스타 클론.",
    },
    CoffeeVariety {
        name: "BRS 2299",
        name_ko: "BRS 2299",
        group: GeneticGroup::Congo,
        wcr_slug: Some("brs-2299"),
        lineage: "Embrapa Brazil Conilon/Robusta clone",
        summary: "브라질 Embrapa 육성 로부스타 클론(BRS 2299).",
    },
    CoffeeVariety {
        name: "BRS 2336",
        name_ko: "BRS 2336",
        group: GeneticGroup::Congo,
        wcr_slug: Some("brs-2336"),
        lineage: "Embrapa Brazil Conilon/Robusta clone",
        summary: "브라질 Embrapa 육성 로부스타 클론(BRS 2336).",
    },
    CoffeeVariety {
        name: "BRS 2357",
        name_ko: "BRS 2357",
        group: GeneticGroup::Congo,
        wcr_slug: Some("brs-2357"),
        lineage: "Embrapa Brazil Conilon/Robusta clone",
        summary: "브라질 Embrapa 육성 로부스타 클론(BRS 2357).",
    },
    CoffeeVariety {
        name: "BRS 3137",
        name_ko: "BRS 3137",
        group: GeneticGroup::Congo,
        wcr_slug: Some("brs-3137"),
        lineage: "Embrapa Brazil Conilon/Robusta clone",
        summary: "브라질 Embrapa 육성 로부스타 클론(BRS 3137).",
    },
    CoffeeVariety {
        name: "BRS 3193",
        name_ko: "BRS 3193",
        group: GeneticGroup::Congo,
        wcr_slug: Some("brs-3193"),
        lineage: "Embrapa Brazil Conilon/Robusta clone",
        summary: "브라질 Embrapa 육성 로부스타 클론(BRS 3193).",
    },
    CoffeeVariety {
        name: "BRS 3210",
        name_ko: "BRS 3210",
        group: GeneticGroup::Congo,
        wcr_slug: Some("brs-3210"),
        lineage: "Embrapa Brazil Conilon/Robusta clone",
        summary: "브라질 Embrapa 육성 로부스타 클론(BRS 3210).",
    },
    CoffeeVariety {
        name: "BRS 3213",
        name_ko: "BRS 3213",
        group: GeneticGroup::Congo,
        wcr_slug: Some("brs-3213"),
        lineage: "Embrapa Brazil Conilon/Robusta clone",
        summary: "브라질 Embrapa 육성 로부스타 클론(BRS 3213).",
    },
    // Congo x Guinea
    CoffeeVariety {
        name: "BRS 1216",
        name_ko: "BRS 1216",
        group: GeneticGroup::CongoGuinea,
        wcr_slug: Some("brs-1216"),
        lineage: "C. canephora Congo × Guinea (Brazil)",
        summary: "브라질 콘고×기니 교배 로부스타 클론(BRS 1216).",
    },
    CoffeeVariety {
        name: "BRS 2314",
        name_ko: "BRS 2314",
        group: GeneticGroup::CongoGuinea,
        wcr_slug: Some("brs-2314"),
        lineage: "C. canephora Congo × Guinea (Brazil)",
        summary: "브라질 콘고×기니 교배 로부스타 클론(BRS 2314).",
    },
    CoffeeVariety {
        name: "BRS 3220",
        name_ko: "BRS 3220",
        group: GeneticGroup::CongoGuinea,
        wcr_slug: Some("brs-3220"),
        lineage: "C. canephora Congo × Guinea (Brazil)",
        summary: "수확량과 컵 품질이 우수한 브라질 하이브리드 로부스타(BRS 3220).",
    },
    CoffeeVariety {
        name: "Nemaya",
        name_ko: "네마야 (Nemaya)",
        group: GeneticGroup::CongoGuinea,
        wcr_slug: Some("nemaya"),
        lineage: "C. canephora rootstock (Congo × Guinea)",
        summary: "아라비카 접목용 선충 저항성 로부스타 대목 품종.",
    },
    // Guinea
    CoffeeVariety {
        name: "INIFAP 97-15",
        name_ko: "INIFAP 97-15",
        group: GeneticGroup::Guinea,
        wcr_slug: Some("inifap-97-15"),
        lineage: "C. canephora Guinea group (Mexico)",
        summary: "멕시코 INIFAP 선발 기니 그룹 로부스타 클론(Clon 15).",
    },
    CoffeeVariety {
        name: "INIFAP 00-24",
        name_ko: "INIFAP 00-24",
        group: GeneticGroup::Guinea,
        wcr_slug: Some("inifap-00-24"),
        lineage: "C. canephora Guinea group (Mexico)",
        summary: "멕시코 INIFAP 선발 기니 그룹 로부스타 클론(Clon 24).",
    },
    // Uganda (KR-1 ~ KR-10)
    CoffeeVariety {
        name: "KR-1",
        name_ko: "NARO-Kituza KR1",
        group: GeneticGroup::Uganda,
        wcr_slug: Some("kr-1"),
        lineage: "C. canephora Uganda group (Uganda)",
        summary: "우간다 NARO 육성 병해 저항성 로부스타 클론(KR-1).",
    },
    CoffeeVariety {
        name: "KR-2",
        name_ko: "NARO-Kituza KR2",
        group: GeneticGroup::Uganda,
        wcr_slug: Some("kr-2"),
        lineage: "C. canephora Uganda group (Uganda)",
        summary: "우간다 NARO 육성 병해 저항성 로부스타 클론(KR-2).",
    },
    CoffeeVariety {
        name: "KR-3",
        name_ko: "NARO-Kituza KR3",
        group: GeneticGroup::Uganda,
        wcr_slug: Some("kr-3"),
        lineage: "C. canephora Uganda group (Uganda)",
        summary: "우간다 NARO 육성 병해 저항성 로부스타 클론(KR-3).",
    },
    CoffeeVariety {
        name: "KR-4",
        name_ko: "NARO-Kituza KR4",
        group: GeneticGroup::Uganda,
        wcr_slug: Some("kr-4"),
        lineage: "C. canephora Uganda group (Uganda)",
        summary: "우간다 NARO 육성 병해 저항성 로부스타 클론(KR-4).",
    },
    CoffeeVariety {
        name: "KR-5",
        name_ko: "NARO-Kituza KR5",
        group: GeneticGroup::Uganda,
        wcr_slug: Some("kr-5"),
        lineage: "C. canephora Uganda group (Uganda)",
        summary: "우간다 NARO 육성 병해 저항성 로부스타 클론(KR-5).",
    },
    CoffeeVariety {
        name: "KR-6",
        name_ko: "NARO-Kituza KR6",
        group: GeneticGroup::Uganda,
        wcr_slug: Some("kr-6"),
        lineage: "C. canephora Uganda group (Uganda)",
        summary: "우간다 NARO 육성 병해 저항성 로부스타 클론(KR-6).",
    },
    CoffeeVariety {
        name: "KR-7",
        name_ko: "NARO-Kituza KR7",
        group: GeneticGroup::Uganda,
        wcr_slug: Some("kr-7"),
        lineage: "C. canephora Uganda group (Uganda)",
        summary: "우간다 NARO 육성 병해 저항성 로부스타 클론(KR-7).",
    },
    CoffeeVariety {
        name: "KR-8",
        name_ko: "NARO-Kituza KR8",
        group: GeneticGroup::Uganda,
        wcr_slug: Some("kr-8"),
        lineage: "C. canephora Uganda group (Uganda)",
        summary: "우간다 NARO 육성 병해 저항성 로부스타 클론(KR-8).",
    },
    CoffeeVariety {
        name: "KR-9",
        name_ko: "NARO-Kituza KR9",
        group: GeneticGroup::Uganda,
        wcr_slug: Some("kr-9"),
        lineage: "C. canephora Uganda group (Uganda)",
        summary: "우간다 NARO 육성 병해 저항성 로부스타 클론(KR-9).",
    },
    CoffeeVariety {
        name: "KR-10",
        name_ko: "NARO-Kituza KR10",
        group: GeneticGroup::Uganda,
        wcr_slug: Some("kr-10"),
        lineage: "C. canephora Uganda group (Uganda)",
        summary: "우간다 NARO 육성 병해 저항성 로부스타 클론(KR-10).",
    },
    // Uganda (Roubi 1 ~ Roubi 10)
    CoffeeVariety {
        name: "Roubi 1",
        name_ko: "루비 1 (Roubi 1)",
        group: GeneticGroup::Uganda,
        wcr_slug: Some("roubi-1"),
        lineage: "C. canephora Uganda/Congo lineage",
        summary: "WCR 로부스타 카탈로그의 루비 1 클론.",
    },
    CoffeeVariety {
        name: "Roubi 2",
        name_ko: "루비 2 (Roubi 2)",
        group: GeneticGroup::Uganda,
        wcr_slug: Some("roubi-2"),
        lineage: "C. canephora Uganda/Congo lineage",
        summary: "WCR 로부스타 카탈로그의 루비 2 클론.",
    },
    CoffeeVariety {
        name: "Roubi 3",
        name_ko: "루비 3 (Roubi 3)",
        group: GeneticGroup::Uganda,
        wcr_slug: None,
        lineage: "C. canephora Uganda/Congo lineage (WCR diagram)",
        summary: "WCR 유전 계통도에 표기된 루비 3 클론.",
    },
    CoffeeVariety {
        name: "Roubi 4",
        name_ko: "루비 4 (Roubi 4)",
        group: GeneticGroup::Uganda,
        wcr_slug: Some("roubi-3"),
        lineage: "C. canephora Uganda/Congo lineage",
        summary: "WCR 로부스타 카탈로그의 루비 4 클론.",
    },
    CoffeeVariety {
        name: "Roubi 5",
        name_ko: "루비 5 (Roubi 5)",
        group: GeneticGroup::Uganda,
        wcr_slug: Some("roubi-4"),
        lineage: "C. canephora Uganda/Congo lineage",
        summary: "WCR 로부스타 카탈로그의 루비 5 클론.",
    },
    CoffeeVariety {
        name: "Roubi 6",
        name_ko: "루비 6 (Roubi 6)",
        group: GeneticGroup::Uganda,
        wcr_slug: Some("roubi-6"),
        lineage: "C. canephora Uganda/Congo lineage",
        summary: "WCR 로부스타 카탈로그의 루비 6 클론.",
    },
    CoffeeVariety {
        name: "Roubi 7",
        name_ko: "루비 7 (Roubi 7)",
        group: GeneticGroup::Uganda,
        wcr_slug: Some("roubi-7"),
        lineage: "C. canephora Uganda/Congo lineage",
        summary: "WCR 로부스타 카탈로그의 루비 7 클론.",
    },
    CoffeeVariety {
        name: "Roubi 8",
        name_ko: "루비 8 (Roubi 8)",
        group: GeneticGroup::Uganda,
        wcr_slug: Some("roubi-8"),
        lineage: "C. canephora Uganda/Congo lineage",
        summary: "WCR 로부스타 카탈로그의 루비 8 클론.",
    },
    CoffeeVariety {
        name: "Roubi 9",
        name_ko: "루비 9 (Roubi 9)",
        group: GeneticGroup::Uganda,
        wcr_slug: Some("roubi-9"),
        lineage: "C. canephora Uganda/Congo lineage",
        summary: "WCR 로부스타 카탈로그의 루비 9 클론.",
    },
    CoffeeVariety {
        name: "Roubi 10",
        name_ko: "루비 10 (Roubi 10)",
        group: GeneticGroup::Uganda,
        wcr_slug: Some("roubi-10"),
        lineage: "C. canephora Uganda/Congo lineage",
        summary: "WCR 로부스타 카탈로그의 루비 10 클론.",
    },
];

/// Standalone utility view exploring coffee varieties and genetic lineage
/// modeled on the World Coffee Research (WCR) Coffee Varieties Catalog.
#[component]
pub fn CoffeeVarietiesView(on_notify: Callback<(String, bool)>) -> impl IntoView {
    let species_filter = RwSignal::new(SpeciesFilter::All);
    let selected_group = RwSignal::new(Option::<GeneticGroup>::None);
    let search_q = RwSignal::new(String::new());

    let open_url = move |url: String| {
        leptos::task::spawn_local(async move {
            if let Err(err) = open_external_url(&url).await {
                on_notify.run((err, true));
            }
        });
    };

    let filtered_varieties = Memo::new(move |_| {
        let sp = species_filter.get();
        let grp = selected_group.get();
        let q = search_q.get().trim().to_lowercase();

        VARIETIES
            .iter()
            .copied()
            .filter(|v| {
                match sp {
                    SpeciesFilter::Arabica if v.group.species() != VarietySpecies::Arabica => {
                        return false;
                    }
                    SpeciesFilter::Robusta if v.group.species() != VarietySpecies::Robusta => {
                        return false;
                    }
                    _ => {}
                }
                if let Some(g) = grp
                    && v.group != g
                {
                    return false;
                }
                if !q.is_empty() {
                    let hit = v.name.to_lowercase().contains(&q)
                        || v.name_ko.contains(&q)
                        || v.group.label_ko().to_lowercase().contains(&q)
                        || v.lineage.to_lowercase().contains(&q)
                        || v.summary.to_lowercase().contains(&q);
                    if !hit {
                        return false;
                    }
                }
                true
            })
            .collect::<Vec<_>>()
    });

    let visible_groups = Memo::new(move |_| {
        let sp = species_filter.get();
        GeneticGroup::all()
            .into_iter()
            .filter(|g| match sp {
                SpeciesFilter::All => true,
                SpeciesFilter::Arabica => g.species() == VarietySpecies::Arabica,
                SpeciesFilter::Robusta => g.species() == VarietySpecies::Robusta,
            })
            .collect::<Vec<_>>()
    });

    view! {
        <section class="stack">
            <div class="page-header">
                <div>
                    <h1>"커피 품종 (Coffee Varieties)"</h1>
                    <p>"World Coffee Research(WCR) 카탈로그 계통도를 참고해 주요 아라비카·로부스타 품종을 탐색하고 공식 페이지로 바로 이동하세요."</p>
                </div>
                <button
                    type="button"
                    class="btn btn-sm"
                    on:click=move |_| open_url(WCR_HOME_URL.to_string())
                >
                    "WCR 품종 카탈로그 열기 ↗"
                </button>
            </div>

            <div class="card stack" style="gap: 0.75rem;">
                <div class="row-between" style="flex-wrap: wrap; gap: 0.5rem;">
                    <strong>"커피 유전 계통 개요 (종 또는 그룹을 클릭하면 아래 품종 검색으로 이동)"</strong>
                    <Show when=move || selected_group.get().is_some() || species_filter.get() != SpeciesFilter::All>
                        <button
                            type="button"
                            class="btn btn-sm"
                            on:click=move |_| {
                                selected_group.set(None);
                                species_filter.set(SpeciesFilter::All);
                            }
                        >
                            "전체 보기"
                        </button>
                    </Show>
                </div>
                <VarietyLineageMap
                    selected_group=selected_group
                    species_filter=species_filter
                />
                <p class="hint" style="margin: 0;">
                    "출처: "
                    <button
                        type="button"
                        class="link-btn"
                        on:click=move |_| open_url(WCR_HOME_URL.to_string())
                    >
                        "World Coffee Research — Coffee Varieties Catalog (varieties.worldcoffeeresearch.org)"
                    </button>
                </p>
            </div>

            <div id="variety-catalog-section" class="card stack" style="gap: 0.85rem;">
                <search>
                    <form class="filter-bar" autocomplete="off" on:submit=move |ev| ev.prevent_default()>
                        <div class="field grow">
                            <label for="variety-search">"품종 검색 (한국어 / English / 계통)"</label>
                            <input
                                id="variety-search"
                                type="search"
                                autocomplete="off"
                                placeholder="예: SL28, 게이샤, Bourbon, Catimor, 파카마라, Robusta..."
                                prop:value=move || search_q.get()
                                on:input=move |ev| search_q.set(event_target_value(&ev))
                            />
                        </div>
                        <div class="field" style="flex: 0 0 auto;">
                            <label>"커피 종"</label>
                            <div class="time-mode-toggle" role="group" aria-label="커피 종 필터">
                                {[
                                    (SpeciesFilter::All, "전체"),
                                    (SpeciesFilter::Arabica, "아라비카"),
                                    (SpeciesFilter::Robusta, "로부스타"),
                                ]
                                .into_iter()
                                .map(|(val, lbl)| {
                                    view! {
                                        <button
                                            type="button"
                                            class=move || if species_filter.get() == val { "time-mode-btn active" } else { "time-mode-btn" }
                                            aria-pressed=move || if species_filter.get() == val { "true" } else { "false" }
                                            on:click=move |_| {
                                                species_filter.set(val);
                                                if let Some(cur) = selected_group.get_untracked() {
                                                    let keep = match val {
                                                        SpeciesFilter::All => true,
                                                        SpeciesFilter::Arabica => cur.species() == VarietySpecies::Arabica,
                                                        SpeciesFilter::Robusta => cur.species() == VarietySpecies::Robusta,
                                                    };
                                                    if !keep {
                                                        selected_group.set(None);
                                                    }
                                                }
                                            }
                                        >
                                            {lbl}
                                        </button>
                                    }
                                })
                                .collect_view()}
                            </div>
                        </div>
                    </form>
                </search>

                <div class="metric-strip" role="group" aria-label="유전 그룹 필터">
                    <button
                        type="button"
                        class=move || if selected_group.get().is_none() { "chip-btn active" } else { "chip-btn" }
                        on:click=move |_| selected_group.set(None)
                    >
                        "전체 그룹"
                    </button>
                    {move || {
                        visible_groups
                            .get()
                            .into_iter()
                            .map(|grp| {
                                let border = format!("border-color: {};", grp.color());
                                view! {
                                    <button
                                        type="button"
                                        class=move || if selected_group.get() == Some(grp) { "chip-btn active" } else { "chip-btn" }
                                        style=border
                                        on:click=move |_| {
                                            if selected_group.get_untracked() == Some(grp) {
                                                selected_group.set(None);
                                            } else {
                                                selected_group.set(Some(grp));
                                            }
                                        }
                                    >
                                        {grp.label_ko()}
                                    </button>
                                }
                            })
                            .collect_view()
                    }}
                </div>
            </div>

            {move || {
                let items = filtered_varieties.get();
                if items.is_empty() {
                    view! {
                        <div class="empty-state">
                            <p>"조건에 일치하는 커피 품종이 없습니다."</p>
                        </div>
                    }.into_any()
                } else {
                    view! {
                        <div class="card-grid variety-grid">
                            {items.into_iter().map(|v| {
                                let url = v.target_url();
                                let action_label = if v.has_detail_page() {
                                    "WCR 상세 ↗"
                                } else {
                                    "WCR 카탈로그 ↗"
                                };
                                let badge_style = format!("border-inline-start: 4px solid {};", v.group.color());
                                let title_text = if v.name_ko.is_empty() || v.name_ko == v.name {
                                    v.name.to_string()
                                } else {
                                    format!("{} ({})", v.name, v.name_ko)
                                };
                                view! {
                                    <button
                                        type="button"
                                        class="card stack variety-card"
                                        style=badge_style
                                        on:click=move |_| open_url(url.clone())
                                    >
                                        <div class="row-between" style="gap: 0.4rem; align-items: flex-start; width: 100%;">
                                            <strong class="variety-card-title">{title_text}</strong>
                                            <span class="variety-card-ext">{action_label}</span>
                                        </div>
                                        <div class="metric-strip">
                                            <span class="metric-chip">{v.group.label_ko()}</span>
                                            <span class="metric-chip">{v.group.species().label_ko()}</span>
                                        </div>
                                        <p class="card-meta" style="margin: 0; text-align: start;">{v.summary}</p>
                                        <span class="hint" style="text-align: start;">{v.lineage}</span>
                                    </button>
                                }
                            }).collect_view()}
                        </div>
                    }.into_any()
                }
            }}

            <footer class="hint" style="text-align: center; padding-block: 0.5rem;">
                "품종 분류·계통 및 상세 정보 출처: World Coffee Research (WCR) Coffee Varieties Catalog — "
                <button
                    type="button"
                    class="link-btn"
                    on:click=move |_| open_url(WCR_ARABICA_URL.to_string())
                >
                    "Arabica"
                </button>
                " · "
                <button
                    type="button"
                    class="link-btn"
                    on:click=move |_| open_url(WCR_ROBUSTA_URL.to_string())
                >
                    "Robusta"
                </button>
            </footer>
        </section>
    }
}

/// Interactive simplified SVG map of WCR's coffee genetic lineage diagram.
#[component]
fn VarietyLineageMap(
    selected_group: RwSignal<Option<GeneticGroup>>,
    species_filter: RwSignal<SpeciesFilter>,
) -> impl IntoView {
    struct Node {
        group: GeneticGroup,
        x: f64,
        y: f64,
        r: f64,
        label: &'static str,
        sub: &'static str,
    }

    let arabica_nodes = [
        Node {
            group: GeneticGroup::EthiopianLandrace,
            x: 245.0,
            y: 92.0,
            r: 40.0,
            label: "Ethiopian",
            sub: "Landrace",
        },
        Node {
            group: GeneticGroup::Typica,
            x: 112.0,
            y: 170.0,
            r: 36.0,
            label: "Typica",
            sub: "티피카",
        },
        Node {
            group: GeneticGroup::F1Hybrid,
            x: 346.0,
            y: 158.0,
            r: 36.0,
            label: "F1 Hybrid",
            sub: "하이브리드",
        },
        Node {
            group: GeneticGroup::Bourbon,
            x: 158.0,
            y: 282.0,
            r: 38.0,
            label: "Bourbon",
            sub: "버번",
        },
        Node {
            group: GeneticGroup::BourbonTypica,
            x: 102.0,
            y: 356.0,
            r: 32.0,
            label: "B × T",
            sub: "교배군",
        },
        Node {
            group: GeneticGroup::Sarchimor,
            x: 356.0,
            y: 274.0,
            r: 36.0,
            label: "Sarchimor",
            sub: "사르치모르",
        },
        Node {
            group: GeneticGroup::Catimor,
            x: 398.0,
            y: 348.0,
            r: 34.0,
            label: "Catimor",
            sub: "카티모르",
        },
        Node {
            group: GeneticGroup::IntrogressedArabica,
            x: 454.0,
            y: 222.0,
            r: 30.0,
            label: "Timor",
            sub: "Hybrid",
        },
    ];

    let robusta_nodes = [
        Node {
            group: GeneticGroup::RobustaCongensis,
            x: 562.0,
            y: 120.0,
            r: 32.0,
            label: "CxR",
            sub: "콘젠시스",
        },
        Node {
            group: GeneticGroup::Congo,
            x: 736.0,
            y: 112.0,
            r: 34.0,
            label: "Congo",
            sub: "콩고",
        },
        Node {
            group: GeneticGroup::CongoGuinea,
            x: 794.0,
            y: 224.0,
            r: 32.0,
            label: "C × G",
            sub: "콩고×기니",
        },
        Node {
            group: GeneticGroup::Guinea,
            x: 760.0,
            y: 324.0,
            r: 30.0,
            label: "Guinea",
            sub: "기니",
        },
        Node {
            group: GeneticGroup::Uganda,
            x: 646.0,
            y: 354.0,
            r: 32.0,
            label: "Uganda",
            sub: "우간다",
        },
    ];

    let pick_group = move |grp: GeneticGroup| {
        if selected_group.get_untracked() == Some(grp) {
            selected_group.set(None);
        } else {
            selected_group.set(Some(grp));
            species_filter.set(match grp.species() {
                VarietySpecies::Arabica => SpeciesFilter::Arabica,
                VarietySpecies::Robusta => SpeciesFilter::Robusta,
            });
            scroll_to_variety_catalog();
        }
    };

    let pick_species = move |sp: SpeciesFilter| {
        selected_group.set(None);
        if species_filter.get_untracked() == sp {
            species_filter.set(SpeciesFilter::All);
        } else {
            species_filter.set(sp);
            scroll_to_variety_catalog();
        }
    };

    view! {
        <div class="lineage-map-wrap">
            <svg
                class="lineage-map-svg"
                viewBox="0 0 860 416"
                role="img"
                aria-label="World Coffee Research 기반 커피 유전 계통도"
            >
                // Large species halos matching WCR chart
                <circle cx="268" cy="222" r="196" fill="var(--bg-surface-alt)" stroke="var(--border)" stroke-width="1.5" />
                <circle cx="672" cy="226" r="168" fill="var(--bg-surface-alt)" stroke="var(--border)" stroke-width="1.5" />

                // Related ancestor species
                <circle cx="84" cy="60" r="28" fill="#6d6e71" opacity="0.92" />
                <text x="84" y="54" text-anchor="middle" dominant-baseline="middle" fill="#ffffff" font-size="8" font-weight="700">"C."</text>
                <text x="84" y="66" text-anchor="middle" dominant-baseline="middle" fill="#ffffff" font-size="7.5" font-weight="700">"eugenioides"</text>
                <circle cx="482" cy="48" r="28" fill="#6d6e71" opacity="0.92" />
                <text x="482" y="42" text-anchor="middle" dominant-baseline="middle" fill="#ffffff" font-size="8" font-weight="700">"C."</text>
                <text x="482" y="54" text-anchor="middle" dominant-baseline="middle" fill="#ffffff" font-size="7.5" font-weight="700">"congensis"</text>

                // Lineage connector lines
                <line x1="104" y1="74" x2="218" y2="196" stroke="var(--border-strong)" stroke-width="1.2" stroke-dasharray="4 3" />
                <line x1="482" y1="72" x2="538" y2="104" stroke="var(--border-strong)" stroke-width="1.2" stroke-dasharray="4 3" />
                <line x1="480" y1="222" x2="612" y2="222" stroke="var(--border-strong)" stroke-width="1.5" />
                <line x1="252" y1="222" x2="245" y2="132" stroke="var(--border-strong)" stroke-width="1.2" />
                <line x1="252" y1="222" x2="148" y2="180" stroke="var(--border-strong)" stroke-width="1.2" />
                <line x1="252" y1="222" x2="194" y2="268" stroke="var(--border-strong)" stroke-width="1.2" />
                <line x1="252" y1="222" x2="314" y2="174" stroke="var(--border-strong)" stroke-width="1.2" />
                <line x1="252" y1="222" x2="322" y2="258" stroke="var(--border-strong)" stroke-width="1.2" />
                <line x1="158" y1="320" x2="128" y2="338" stroke="var(--border-strong)" stroke-width="1.2" />
                <line x1="112" y1="206" x2="104" y2="324" stroke="var(--border-strong)" stroke-width="1.1" stroke-dasharray="3 3" />
                <line x1="426" y1="234" x2="390" y2="258" stroke="var(--border-strong)" stroke-width="1.2" />
                <line x1="444" y1="250" x2="412" y2="318" stroke="var(--border-strong)" stroke-width="1.2" />

                <line x1="654" y1="222" x2="584" y2="144" stroke="var(--border-strong)" stroke-width="1.2" />
                <line x1="654" y1="222" x2="718" y2="138" stroke="var(--border-strong)" stroke-width="1.2" />
                <line x1="654" y1="222" x2="762" y2="224" stroke="var(--border-strong)" stroke-width="1.2" />
                <line x1="654" y1="222" x2="736" y2="306" stroke="var(--border-strong)" stroke-width="1.2" />
                <line x1="654" y1="222" x2="650" y2="322" stroke="var(--border-strong)" stroke-width="1.2" />

                // Clickable species hub circles
                <g
                    class=move || {
                        if species_filter.get() == SpeciesFilter::Arabica && selected_group.get().is_none() {
                            "lineage-node active"
                        } else {
                            "lineage-node"
                        }
                    }
                    role="button"
                    aria-label="아라비카 (C. arabica) 품종 보기"
                    on:click=move |_| pick_species(SpeciesFilter::Arabica)
                >
                    <circle cx="252" cy="222" r="44" fill="#9a6e37" stroke="var(--bg-surface)" stroke-width="2.5" />
                    <text x="252" y="216" text-anchor="middle" dominant-baseline="middle" fill="#ffffff" font-size="11" font-weight="800">"C. arabica"</text>
                    <text x="252" y="232" text-anchor="middle" dominant-baseline="middle" fill="#f7ebdd" font-size="9">"아라비카"</text>
                </g>

                <g
                    class=move || {
                        if species_filter.get() == SpeciesFilter::Robusta && selected_group.get().is_none() {
                            "lineage-node active"
                        } else {
                            "lineage-node"
                        }
                    }
                    role="button"
                    aria-label="로부스타 (C. canephora) 품종 보기"
                    on:click=move |_| pick_species(SpeciesFilter::Robusta)
                >
                    <circle cx="654" cy="222" r="48" fill="#1b6789" stroke="var(--bg-surface)" stroke-width="2.5" />
                    <text x="654" y="216" text-anchor="middle" dominant-baseline="middle" fill="#ffffff" font-size="11" font-weight="800">"C. canephora"</text>
                    <text x="654" y="232" text-anchor="middle" dominant-baseline="middle" fill="#e1f2f9" font-size="9">"로부스타"</text>
                </g>

                // Interactive group nodes
                {arabica_nodes.into_iter().chain(robusta_nodes).map(|n| {
                    let grp = n.group;
                    let fill = grp.color();
                    view! {
                        <g
                            class=move || {
                                if selected_group.get() == Some(grp) {
                                    "lineage-node active"
                                } else {
                                    "lineage-node"
                                }
                            }
                            on:click=move |_| pick_group(grp)
                        >
                            <circle
                                cx=format!("{:.0}", n.x)
                                cy=format!("{:.0}", n.y)
                                r=format!("{:.0}", n.r)
                                fill=fill
                                stroke="var(--bg-surface)"
                                stroke-width="2.5"
                            />
                            <text
                                x=format!("{:.0}", n.x)
                                y=format!("{:.0}", n.y - 5.0)
                                text-anchor="middle"
                                dominant-baseline="middle"
                                fill="#ffffff"
                                font-size="10.5"
                                font-weight="800"
                            >
                                {n.label}
                            </text>
                            <text
                                x=format!("{:.0}", n.x)
                                y=format!("{:.0}", n.y + 9.0)
                                text-anchor="middle"
                                dominant-baseline="middle"
                                fill="#ffffff"
                                font-size="9"
                                opacity="0.94"
                            >
                                {n.sub}
                            </text>
                        </g>
                    }
                }).collect_view()}
            </svg>
        </div>
    }
}

fn scroll_to_variety_catalog() {
    #[cfg(target_arch = "wasm32")]
    {
        if let Some(el) = web_sys::window()
            .and_then(|w| w.document())
            .and_then(|d| d.get_element_by_id("variety-catalog-section"))
        {
            el.scroll_into_view();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_varieties_build_valid_wcr_https_urls() {
        assert!(VARIETIES.len() >= 110);
        for v in VARIETIES {
            assert!(
                !v.name.contains(" / ") && !v.name.contains(" ~ "),
                "Bundled series variety must be split individually: {}",
                v.name
            );
            let url = v.target_url();
            assert!(
                url.starts_with("https://varieties.worldcoffeeresearch.org/"),
                "Unexpected URL for {}: {url}",
                v.name
            );
        }
        let sl28 = VARIETIES.iter().find(|v| v.name == "SL28").unwrap();
        assert_eq!(
            sl28.target_url(),
            "https://varieties.worldcoffeeresearch.org/varieties/sl28"
        );
        let geisha = VARIETIES
            .iter()
            .find(|v| v.name == "Geisha (Panama)")
            .unwrap();
        assert_eq!(
            geisha.target_url(),
            "https://varieties.worldcoffeeresearch.org/varieties/geisha-panama"
        );
    }
}
