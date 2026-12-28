//! What Revit calls its built-in families, in the language of a file.
//!
//! A file doesn't hold these names. Revit gives them in the language it runs in, and the file
//! says which that was when it was last saved (`BasicFileInfo::locale`, RE-123). Those here are
//! Revit's own answers in each of its languages, from 2024 to 2027 (RE-622).

use crate::RevitFile;
use std::ops::RangeInclusive;

/// The languages Revit comes in besides English, by a file's code for them.
const LANGUAGES: [&str; 12] = [
    "ESP", "FRA", "DEU", "ITA", "PTB", "PLK", "CSY", "RUS", "JPN", "KOR", "CHS", "CHT",
];

/// The built-in names in the language of one file.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Names {
    /// Its place in [`LANGUAGES`]. None is English, and any that Revit doesn't come in.
    language: Option<usize>,
    /// The Revit that saved the file.
    release: u32,
}

impl Names {
    pub(crate) fn of(rf: &mut RevitFile) -> Self {
        let info = rf.basic_file_info().ok();
        let release = info.as_ref().map_or(0, |info| info.version);
        let locale = info.and_then(|info| info.locale);
        let language = locale.and_then(|code| LANGUAGES.iter().position(|known| *known == code));
        Self { language, release }
    }

    /// What Revit calls `english`, as it's called in English. One that isn't in the table keeps
    /// that name.
    pub(crate) fn name(self, english: &'static str) -> &'static str {
        self.within(NAMES, english)
    }

    /// The name of a stair of `family`: that, the word for a stair, and its ElementId.
    pub(crate) fn stair(self, family: &'static str, id: impl std::fmt::Display) -> String {
        format!("{}:{}:{id}", self.name(family), self.name("Stair"))
    }

    /// The family of an assembly named by `category`: `Pipes Assembly`, or `Montaje Tuberías`.
    /// `None` for a category that's part of another, whose name Revit may write otherwise.
    pub(crate) fn assembly(self, category: i64) -> Option<String> {
        let category = crate::partition_element_records::builtin_category_name(category)
            .filter(|name| !name.contains(':'))?;
        let family = self.name("{} Assembly");
        Some(family.replace("{}", self.within(CATEGORIES, category)))
    }

    fn within(self, table: &[(&str, [&'static str; 12])], english: &'static str) -> &'static str {
        let Some(at) = self.language else {
            return english;
        };
        let changed = CHANGED.iter().find(|(name, language, releases, _)| {
            *name == english && *language == LANGUAGES[at] && releases.contains(&self.release)
        });
        if let Some(&(.., name)) = changed {
            return name;
        }
        let known = table.iter().find(|(name, _)| *name == english);
        known.map_or(english, |(_, names)| names[at])
    }
}

/// Names that Revit changed: what one is in a language on some releases. On the others it's as in
/// [`NAMES`] or [`CATEGORIES`].
#[rustfmt::skip]
const CHANGED: &[(&str, &str, RangeInclusive<u32>, &str)] = &[
    ("Electrical Equipment", "KOR", 2026..=u32::MAX, "전기 장비"),
    ("Shape", "KOR", 2026..=u32::MAX, "쉐이프"),
    ("Slab Edge", "CHT", 2027..=u32::MAX, "結構樓板邊緣"),
    ("Sloped Glazing", "ESP", 2027..=u32::MAX, "Acristalamiento inclinado"),
    ("Spaces", "KOR", 2027..=u32::MAX, "공백"),
    ("Specialty Equipment", "RUS", 2026..=u32::MAX, "Спец. оборудование"),
    ("Structural Rebar", "DEU", 0..=2024, "Bewehrung - Stabstahl"),
    ("Structural Rebar", "FRA", 2027..=u32::MAX, "Armature structurelle"),
    ("Structural Rebar", "PLK", 2026..=u32::MAX, "Zbrojenie konstrukcyjne"),
    ("Toposolid", "DEU", 0..=2024, "Geländevolumenkörper"),
    ("Wall Sweep", "CHT", 2026..=u32::MAX, "牆飾條"),
];

/// The built-in families and the other words Revit puts in a name, in the order of [`LANGUAGES`].
#[rustfmt::skip]
const NAMES: &[(&str, [&str; 12])] = &[
    ("Assembled Stair", ["Escalera ensamblada", "Escalier assemblé", "Zusammengebaute Treppe", "Scala assemblata", "Escada montada", "Schody montowane", "Montované schodiště", "Смонтированная лестница", "鉄骨階段", "조합된 계단", "组合楼梯", "組合樓梯"]),
    ("{} Assembly", ["Montaje {}", "Assemblage {}", "{} Baugruppe", "Assieme {}", "Montagem {}", "Zespół {}", "Sestava {}", "Сборка {}", "{} アセンブリ", "{} 조합", "{} 部件", "{} 組合"]),
    ("Basic Roof", ["Cubierta básica", "Toit de base", "Basisdach", "Tetto di base", "Telhado básico", "Dach podstawowy", "Základní střecha", "Базовая крыша", "標準屋根", "기본 지붕", "基本屋顶", "基本屋頂"]),
    ("Basic Wall", ["Muro básico", "Mur de base", "Basiswand", "Muro di base", "Parede básica", "Ściana podstawowa", "Základní stěna", "Базовая стена", "標準壁", "기본 벽", "基本墙", "基本牆"]),
    ("Cable Tray with Fittings", ["Bandeja de cables con uniones", "Chemin de câbles avec raccords", "Kabeltrasse mit Formteilen", "Passerella con raccordi", "Bandeja de cabos com conexões", "Drabinka kablowa ze złączkami", "Kabelová lávka s tvarovkami", "Кабельный лоток с соединительными деталями", "ケーブル ラックと継手", "부속이 있는 케이블 트레이", "带配件的电缆桥架", "含配件的電纜架"]),
    ("Cast-In-Place Stair", ["Escalera moldeada in situ", "Escalier coulé sur place", "Ortbetontreppe", "Scala gettata in opera", "Escada moldada no local", "Schody odlewane na miejscu", "Monolitické schodiště", "Монолитная лестница", "現場打ち階段", "현장타설 계단", "现场浇注楼梯", "現場澆注樓梯"]),
    ("Compound Ceiling", ["Techo compuesto", "Plafond composé", "Deckensystem", "Controsoffitto composto", "Forro composto", "Sufit złożony", "Vícevrstvý podhled", "Многослойный потолок", "天井", "복합 천장", "复合天花板", "複合天花板"]),
    ("Conduit with Fittings", ["Tubo con uniones", "Conduit avec raccords", "Leerrohr mit Formteilen", "Tubo protettivo con raccordi", "Conduite com conexões", "Rura kablowa ze złączkami", "Elektroinstalační trubka s tvarovkami", "Короб с соединительными деталями", "電線管と継手", "부속류가 있는 전선관", "带配件的线管", "含配件的電管"]),
    ("Conduit without Fittings", ["Tubo sin uniones", "Conduit sans raccords", "Leerrohr ohne Formteile", "Tubo protettivo senza raccordi", "Conduite sem conexões", "Rura kablowa bez złączek", "Elektroinstalační trubka bez tvarovek", "Короб без соединительных деталей", "継手なしの電線管", "부속류가 없는 전선관", "无配件的线管", "不含配件的電管"]),
    ("Curtain Wall", ["Muro cortina", "Mur-rideau", "Fassade", "Facciata continua", "Parede cortina", "Ściana osłonowa", "Obvodový plášť", "Витраж", "カーテンウォール", "커튼월", "幕墙", "帷幕牆"]),
    ("Flex Duct Round", ["Conducto flexible redondo", "Gaine flexible circulaire", "Flexkanal rund", "Condotto flessibile circolare", "Duto flexível redondo", "Okrągły przewód elastyczny", "Kulaté ohebné potrubí", "Гибкий воздуховод круглого сечения", "フレキシブル ダクト丸型", "플렉시블 덕트 원형", "圆形软风管", "圓形撓性風管"]),
    ("Floor", ["Suelo", "Sol", "Geschossdecke", "Pavimento", "Piso", "Strop", "Podlaha", "Перекрытие", "床", "바닥", "楼板", "樓板"]),
    ("Foundation Slab", ["Losa de cimentación", "Radier", "Bodenplatte", "Platea", "Laje de fundação", "Płyta fundamentowa", "Základová deska", "Фундаментная плита", "べた基礎", "기초 슬래브", "基础底板", "基礎底板"]),
    ("Gutter", ["Canalón", "Gouttière", "Rinne", "Grondaia", "Calha", "Rynna", "Okap", "Желоб", "スイープ 樋", "거터", "檐沟", "邊溝"]),
    ("Level", ["Nivel", "Niveau", "Ebene", "Livello", "Nível", "Poziom", "Podlaží", "Уровень", "レベル", "레벨", "标高", "樓層"]),
    (" (members excluded)", [" (elementos excluidos)", " (membre exclu)", " (Mitglieder ausgeschlossen)", " (elementi esclusi)", " (membros excluídos)", " (wykluczone elementy)", " (vyloučené prvky)", " (исключенные компоненты)", " (除外された要素)", " (제외된 부재)", " (已排除的成员)", " (排除的成員)"]),
    ("Model Group", ["Grupo de modelo", "Groupe de modèles", "Modellgruppe", "Gruppo di modello", "Grupo de modelos", "Grupa modelu", "Modelová skupina", "Группа модели", "モデル グループ", "모델 그룹", "模型组", "模型群組"]),
    ("Model Text", ["Texto de modelo", "Texte 3D", "Modelltext", "Testo modello", "Texto do modelo", "Tekst modelowy", "Modelový text", "Текст модели", "立体文字", "입체 문자", "模型文字", "模型文字"]),
    ("Monolithic Landing", ["Descansillo monolítico", "Palier monobloc", "Massivtreppenpodest", "Pianerottolo monolitico", "Patamar monolítico", "Spocznik monolityczny", "Monolitická podesta", "Монолитная площадка", "一体型の踊り場", "일체형 계단참", "整体平台", "整體平台"]),
    ("Monolithic Run", ["Tramo monolítico", "Volée monobloc", "Massivtreppenlauf", "Rampa monolitica", "Lance monolítico", "Bieg monolityczny", "Monolitické rameno", "Монолитный марш", "一体型の階段経路", "일체형 계단진행", "整体梯段", "整體梯段"]),
    ("Non-Monolithic Landing", ["Descansillo no monolítico", "Palier non-monobloc", "Podest (nicht massiv)", "Pianerottolo non monolitico", "Patamar não monolítico", "Spocznik niemonolityczny", "Nemonolitická podesta", "Немонолитная площадка", "非一体型の踊り場", "비일체형 계단참", "非整体平台", "非整體平台"]),
    ("Non-Monolithic Run", ["Tramo no monolítico", "Volée non-monobloc", "Treppenlauf (nicht massiv)", "Rampa non monolitica", "Lance não monolítico", "Bieg niemonolityczny", "Nemonolitické rameno", "Немонолитный марш", "非一体型の階段経路", "비일체형 계단진행", "非整体梯段", "非整體梯段"]),
    ("Oval Duct", ["Conducto oval", "Gaine oblongue", "Oval", "Condotto ovale", "Duto oval", "Kanał owalny", "Oválné potrubí", "Воздуховод овального сечения", "楕円型ダクト", "타원 덕트", "椭圆形风管", "橢圓形風管"]),
    ("Pad", ["Plataforma", "Terre-plein", "Sohle", "Piattaforma", "Plataforma", "Płyta", "Deska", "Основание", "舗装", "패드", "建筑地坪", "建築地坪"]),
    ("Pipe Types", ["Tipos de tubería", "Canalisation", "Rohrtypen", "Tubazione", "Tipos de tubos", "Typy rur", "Typy trubek", "Типы трубопроводов", "配管タイプ", "배관 유형", "管道类型", "管類型"]),
    ("Precast Stair", ["Escalera prefabricada", "Escalier préfabriqué", "Betonfertigteil-Treppe", "Scala prefabbricata", "Escada pré-moldada", "Schody prefabrykowane", "Prefabrikované schodiště", "Сборная лестница", "プレキャスト階段", "프리캐스트 계단", "预浇注楼梯", "預鑄樓梯"]),
    ("Project Information", ["Información de proyecto", "Informations sur le projet", "Projektinformationen", "Informazioni sul progetto", "Informações do projeto", "Informacje o projekcie", "Informace o projektu", "Сведения о проекте", "プロジェクト情報", "프로젝트 정보", "项目信息", "專案資訊"]),
    ("Railing", ["Barandilla", "Garde-corps", "Geländer", "Ringhiera", "Guarda-corpo", "Poręcz", "Zábradlí", "Ограждение", "手摺", "난간", "栏杆扶手", "欄杆扶手"]),
    ("Ramp", ["Rampa", "Rampe d'accès", "Rampe", "Rampa inclinata", "Rampa", "Rampa", "Rampa", "Пандус", "スロープ", "경사로", "坡道", "坡道"]),
    ("Rebar Bar", ["Barra de armadura", "Barre d'armature", "Bewehrungseisen", "Barra dell'armatura", "Barra do vergalhão", "Pręt zbrojeniowy", "Tyč výztuže", "Арматурный стержень", "鉄筋棒", "보강 철근", "钢筋", "直筋"]),
    ("Rectangular Duct", ["Conducto rectangular", "Gaine rectangulaire", "Rechteck", "Condotto rettangolare", "Duto retangular", "Kanał prostokątny", "Hranaté potrubí", "Воздуховод прямоугольного сечения", "角型ダクト", "직사각형 덕트", "矩形风管", "矩形風管"]),
    ("Round Duct", ["Conducto redondo", "Gaine circulaire", "Rund", "Condotto circolare", "Duto redondo", "Kanał okrągły", "Kulaté potrubí", "Воздуховод круглого сечения", "丸型ダクト", "원형 덕트", "圆形风管", "圓形風管"]),
    ("Shape", ["Forma", "Forme", "Form", "Forma", "Forma", "Kształt", "Tvar", "Форма", "形状", "모양", "形状", "造型"]),
    ("Slab Edge", ["Borde de losa", "Bord de dalle", "Plattenkante", "Bordo solaio", "Viga de borda", "Krawędź płyty stropowej", "Hrana desky", "Ребро плиты", "スラブ エッジ", "슬래브 모서리", "楼板边缘", "樓板邊緣"]),
    ("Sloped Glazing", ["Cristalera inclinada", "Vitres inclinées", "Dachverglasung", "Vetrata inclinata", "Vidraça inclinada", "Połacie przeszklone", "Skloněné zasklení", "Наклонное остекление", "ガラス屋根", "경사 유리", "玻璃斜窗", "玻璃斜窗"]),
    ("Stair", ["Escalera", "Escalier", "Treppe", "Scala", "Escada", "Schody", "Schodiště", "Лестница", "階段", "계단", "楼梯", "樓梯"]),
    ("Structural Area Reinforcement", ["Refuerzo de área estructural", "Armature surfacique", "Bewehrung - Verlegebereich Fläche", "Armatura su area strutturale", "Armadura estrutural da área", "Konstrukcyjne zbrojenie powierzchniowe", "Konstrukční výztuž plochy", "Армирование по площади несущей конструкции", "構造面配筋", "구조 구역 철근 배근", "结构区域钢筋", "結構區域配筋"]),
    ("Structural Beam System", ["Sistema de vigas estructurales", "Réseau de poutres", "Trägersystem", "Sistema di travi strutturali", "Sistema de viga estrutural", "Układ belek konstrukcyjnych", "Systém konstrukčních nosníků", "Балочная система", "構造梁システム", "구조 보 시스템", "结构梁系统", "結構樑系統"]),
    ("Sub-Division", ["Subdivisión", "Sous-division", "Unterteilung", "Suddivisione", "Subdivisão", "Podpodział", "Částečné oddělení", "Область топотела", "サブ区画", "구획", "细分", "子分區"]),
    ("Subregion", ["Subregión", "Sous-région", "Unterregion", "Sottoregione", "Sub-região", "Obszar podrzędny", "Podoblast", "Область поверхности", "サブ領域", "소구역", "子面域", "附屬範圍"]),
    ("Surface", ["Superficie", "Surface", "Oberfläche", "Superficie", "Superfície", "Powierzchnia", "Povrch", "Поверхность", "サーフェス", "표면", "表面", "表面"]),
    ("Toposolid", ["Sólido topográfico", "Solide topographique", "Geländemodell", "Solido topografico", "Sólido topográfico", "Bryła terenu", "Terénní útvar", "Топотело", "地形ソリッド", "지형 솔리드", "地形实体", "地形實體"]),
    ("Wall Foundation", ["Cimentación de muro", "Semelle filante", "Wandfundament", "Cordolo", "Fundação da parede", "Ława fundamentowa", "Základové pasy", "Ленточный фундамент", "布基礎", "벽 기초", "条形基础", "牆基礎"]),
    ("Wall Sweep", ["Barrido de muro", "Profil en relief", "Profilierte Wand", "Estrusione muro", "Moldura de parede", "Gzyms", "Přídavek stěny", "Выступающий профиль", "壁スイープ", "벽 스윕", "墙饰条", "牆掃掠"]),
];

/// The categories that can name an assembly, as [`NAMES`].
#[rustfmt::skip]
const CATEGORIES: &[(&str, [&str; 12])] = &[
    ("Air Terminals", ["Terminales de aire", "Bouche d'aération", "Luftdurchlässe", "Bocchettoni", "Terminais de ar", "Urządzenia nawiewne", "Vyústky vzduchotechniky", "Воздухораспределители", "制気口", "공기 터미널", "风口", "空調風口"]),
    ("Assemblies", ["Montajes", "Assemblages", "Baugruppen", "Assiemi", "Montagens", "Zespoły", "Sestavy", "Сборки", "アセンブリ", "조합", "部件", "組合"]),
    ("Cable Tray Fittings", ["Uniones de bandeja de cables", "Raccords de chemins de câbles", "Kabeltrassenformteile", "Raccordi passerella", "Conexões da bandeja de cabos", "Złączki drabinki kablowej", "Tvarovky kabelové lávky", "Соединительные детали кабельных лотков", "ケーブル ラック継手", "케이블 트레이 부속류", "电缆桥架配件", "電纜架配件"]),
    ("Cable Trays", ["Bandejas de cables", "Chemins de câbles", "Kabeltrassen", "Passerelle", "Bandejas de cabos", "Drabinki kablowe", "Kabelové lávky", "Кабельные лотки", "ケーブル ラック", "케이블 트레이", "电缆桥架", "電纜架"]),
    ("Casework", ["Muebles de obra", "Meubles de rangement", "Schreinerarbeiten", "Arredi fissi", "Componentes de gabinete", "Zabudowa", "Truhlářské výrobky", "Шкафы", "造作工事", "케이스워크", "橱柜", "櫥櫃"]),
    ("Ceilings", ["Techos", "Plafonds", "Decken", "Controsoffitti", "Forros", "Sufity", "Podhledy", "Потолки", "天井", "천장", "天花板", "天花板"]),
    ("Columns", ["Pilares", "Poteaux", "Stützen", "Pilastri", "Colunas", "Słupy", "Sloupy", "Колонны", "柱", "기둥", "柱", "柱"]),
    ("Conduit Fittings", ["Uniones de tubo", "Raccords de conduits", "Leerrohrformteile", "Raccordi tubo protettivo", "Conexões do conduite", "Złączki rury kablowej", "Tvarovky elektroinstalační trubky", "Соединительные детали коробов", "電線管継手", "전선관 부속류", "线管配件", "電管配件"]),
    ("Conduits", ["Tubos", "Conduits", "Leerrohr", "Tubi protettivi", "Conduites", "Rury kablowe", "Elektroinstalační trubky", "Короба", "電線管", "전선관", "线管", "電管"]),
    ("Curtain Panels", ["Paneles de muro cortina", "Panneaux de murs-rideaux", "Fassadenelemente", "Pannelli di facciata continua", "Painéis cortina", "Pola ściany osłonowej", "Panely obvodového pláště", "Панели витража", "カーテン パネル", "커튼월 패널", "幕墙嵌板", "帷幕板"]),
    ("Curtain Wall Mullions", ["Montantes de muro cortina", "Meneaux de murs-rideaux", "Fassadenpfosten", "Montanti della facciata continua", "Montantes de parede cortina", "Szprosy ścian osłonowych", "Příčle obvodového pláště", "Импосты витража", "カーテン ウォール マリオン", "커튼월 멀리언", "幕墙竖梃", "帷幕牆豎框"]),
    ("Doors", ["Puertas", "Portes", "Türen", "Porte", "Portas", "Drzwi", "Dveře", "Двери", "ドア", "문", "门", "門"]),
    ("Duct Fittings", ["Uniones de conducto", "Raccords de gaine", "Luftkanalformteile", "Raccordi condotto", "Conexões de duto", "Złączki kanału", "Tvarovky potrubí", "Соединительные детали воздуховодов", "ダクト継手", "덕트 부속", "风管管件", "風管配件"]),
    ("Duct Insulations", ["Aislamientos de conducto", "Isolations des gaines", "Luftkanaldämmung außen", "Isolamenti condotti", "Isolamentos do duto", "Izolacje kanałów", "Izolace potrubí", "Материалы изоляции воздуховодов", "ダクト断熱材", "덕트 단열재", "风管隔热层", "風管隔熱層"]),
    ("Ducts", ["Conductos", "Gaine", "Luftkanäle", "Condotto", "Dutos", "Kanały", "Potrubí", "Воздуховоды", "ダクト", "덕트", "风管", "風管"]),
    ("Electrical Equipment", ["Equipos eléctricos", "Tableaux/Baies", "Elektrische Ausstattung", "Attrezzatura elettrica", "Equipamento elétrico", "Wyposażenie elektryczne", "Elektrické vybavení", "Электрооборудование", "電気設備", "전기 시설물", "电气设备", "電氣設備"]),
    ("Electrical Fixtures", ["Aparatos eléctricos", "Installations électriques", "Elektroinstallationen", "Apparecchi elettrici", "Dispositivos elétricos", "Osprzęt elektryczny", "Elektrická tělesa", "Электрические приборы", "電気器具", "전기 설비", "电气装置", "電氣裝置"]),
    ("Entourage", ["Entorno", "Environnement", "Umgebung", "Contesto", "Ambiente", "Elementy otoczenia", "Stafáž", "Антураж", "点景", "환경", "环境", "點景"]),
    ("Flex Ducts", ["Conductos flexibles", "Gaine flexible", "Flexkanäle", "Condotto flessibile", "Dutos flexíveis", "Przewody elastyczne", "Ohebná potrubí", "Гибкие воздуховоды", "フレキシブル ダクト", "플렉시블 덕트", "软风管", "撓性風管"]),
    ("Floors", ["Suelos", "Sols", "Geschossdecken", "Pavimenti", "Pisos", "Stropy", "Podlahy", "Перекрытия", "床", "바닥", "楼板", "樓板"]),
    ("Furniture Systems", ["Sistemas de mobiliario", "Systèmes de mobilier", "Möbelsysteme", "Sistemi di arredo", "Sistema de mobiliário", "Systemy meblowe", "Nábytkový systém", "Комплекты мебели", "家具システム", "가구 시스템", "家具系统", "家具系統"]),
    ("Furniture", ["Mobiliario", "Mobilier", "Möbel", "Arredi", "Mobiliário", "Meble", "Nábytek", "Мебель", "家具", "가구", "家具", "家具"]),
    ("Generic Models", ["Modelos genéricos", "Modèles génériques", "Allgemeines Modell", "Modelli generici", "Modelos genéricos", "Modele ogólne", "Obecné modely", "Обобщенные модели", "一般モデル", "일반 모델", "常规模型", "一般模型"]),
    ("Lighting Devices", ["Dispositivos de iluminación", "Dispositifs d'éclairage", "Lichtschalter", "Dispositivi di illuminazione", "Dispositivos de iluminação", "Urządzenia oświetleniowe", "Osvětlení", "Выключатели", "照明装置", "조명 장치", "灯具", "照明裝置"]),
    ("Lighting Fixtures", ["Luminarias", "Luminaires", "Leuchten", "Apparecchi per illuminazione", "Luminárias", "Oprawy oświetleniowe", "Osvětlovací tělesa", "Осветительные приборы", "照明器具", "조명 설비", "照明设备", "燈具"]),
    ("Lines", ["Líneas", "Lignes", "Linien", "Linee", "Linhas", "Linie", "Čáry", "Линии", "線分", "선", "线", "線"]),
    ("Mass", ["Masa", "Volume", "Körper", "Massa", "Massa", "Bryła", "Objem", "Формы", "マス", "매스", "体量", "量體"]),
    ("Mechanical Equipment", ["Equipos mecánicos", "Equipement de génie climatique", "HLS-Bauteile", "Attrezzatura meccanica", "Equipamento mecânico", "Wyposażenie mechaniczne", "Mechanická zařízení", "Оборудование", "機械設備", "기계 장비", "机械设备", "機械設備"]),
    ("Parking", ["Aparcamiento", "Parking", "Parkplatz", "Posti auto", "Estacionamento", "Parking", "Parkování", "Парковка", "駐車場", "주차장", "停车场", "停車場"]),
    ("Pipe Accessories", ["Accesorios de tuberías", "Accessoire de canalisation", "Rohrzubehör", "Accessori per tubazioni", "Acessórios do tubo", "Akcesoria rur", "Příslušenství trubek", "Арматура трубопроводов", "配管付属品", "배관 밸브류", "管道附件", "管附件"]),
    ("Pipe Fittings", ["Uniones de tubería", "Raccords de canalisation", "Rohrformteile", "Raccordi tubazione", "Conexões de tubo", "Złączki rurowe", "Tvarovky", "Соединительные детали трубопроводов", "配管継手", "배관 부속류", "管件", "管配件"]),
    ("Pipe Insulations", ["Aislamientos de tubería", "Isolations des canalisations", "Rohrdämmung", "Isolamenti tubazioni", "Isolamentos da tubulação", "Izolacje rur", "Izolace trubky", "Материалы изоляции труб", "配管断熱材", "배관 단열재", "管道隔热层", "管隔熱層"]),
    ("Pipes", ["Tuberías", "Canalisation", "Rohre", "Tubazioni", "Tubulação", "Rury", "Trubky", "Трубы", "配管", "배관", "管道", "管"]),
    ("Planting", ["Vegetación", "Plantes", "Bepflanzung", "Verde", "Vegetação", "Zieleń", "Výsadba", "Озеленение", "植栽", "수목", "植物", "植栽"]),
    ("Plumbing Equipment", ["Equipo de fontanería", "Equipement de plomberie", "Sanitärausstattung", "Attrezzatura idraulica", "Equipamento hidráulico", "Wyposażenie hydrauliczne", "Instalatérská zařízení", "Сантехническое оборудование", "衛生設備", "위생배관 장비", "管道设备", "衛工設備"]),
    ("Plumbing Fixtures", ["Aparatos sanitarios", "Appareils sanitaires", "Sanitärinstallationen", "Apparecchi idraulici", "Peças hidrossanitárias", "Osprzęt hydrauliczny", "Instalační zařizovací předměty", "Сантехнические приборы", "衛生器具", "위생기구", "卫浴装置", "衛工裝置"]),
    ("Railings", ["Barandillas", "Garde-corps", "Geländer", "Ringhiere", "Guarda-corpos", "Poręcze", "Zábradlí", "Ограждение", "手摺", "난간", "栏杆扶手", "欄杆扶手"]),
    ("Roofs", ["Cubiertas", "Toits", "Dächer", "Tetti", "Telhados", "Dachy", "Střechy", "Крыши", "屋根", "지붕", "屋顶", "屋頂"]),
    ("Shaft Openings", ["Aberturas de agujero", "Ouvertures de cages", "Schachtöffnungen", "Cavedii", "Aberturas de shaft", "Otwory szybu", "Otvory šacht", "Проемы для шахты", "シャフト開口部", "샤프트 개구부", "竖井洞口", "豎井開口"]),
    ("Site", ["Emplazamiento", "Site", "Grundstück", "Planimetria", "Terreno", "Teren", "Pozemek", "Генплан", "外構", "대지", "场地", "敷地"]),
    ("Spaces", ["Espacios", "Espaces", "MEP-Räume", "Vani", "Espaços", "Przestrzenie", "Prostory", "Пространства", "スペース", "공간", "空间", "空間"]),
    ("Specialty Equipment", ["Equipos especializados", "Equipement spécialisé", "Sonderausstattung", "Attrezzature speciali", "Equipamento especial", "Sprzęt specjalistyczny", "Speciální vybavení", "Специальное оборудование", "特殊設備", "특수 시설물", "专用设备", "特製設備"]),
    ("Sprinklers", ["Rociadores", "Sprinklers", "Sprinkler", "Estintori", "Sprinklers", "Tryskacze", "Rozstřikovače", "Спринклеры", "スプリンクラ", "스프링클러", "喷头", "撒水頭"]),
    ("Stairs", ["Escaleras", "Escalier", "Treppen", "Scale", "Escadas", "Schody", "Schodiště", "Лестницы", "階段", "계단", "楼梯", "樓梯"]),
    ("Structural Beam Systems", ["Sistemas de vigas estructurales", "Réseaux de poutres", "Trägersysteme", "Sistemi di travi strutturali", "Sistema de viga estrutural", "Układy belek konstrukcyjnych", "Systémy konstrukčních trámů", "Балочные системы", "構造梁システム", "구조 보 시스템", "结构梁系统", "結構樑系統"]),
    ("Structural Columns", ["Pilares estructurales", "Poteaux porteurs", "Tragwerksstützen", "Pilastri strutturali", "Pilares estruturais", "Słupy konstrukcyjne", "Konstrukční sloupy", "Несущие колонны", "構造柱", "구조 기둥", "结构柱", "結構柱"]),
    ("Structural Connections", ["Conexiones estructurales", "Assemblages structurels", "Tragwerksverbindungen", "Collegamenti strutturali", "Conexões estruturais", "Połączenia konstrukcyjne", "Konstrukční přípoje", "Соединения несущих конструкций", "構造接合", "구조 연결", "结构连接", "結構接頭"]),
    ("Structural Foundations", ["Cimentación estructural", "Fondations", "Fundamente", "Fondazioni strutturali", "Fundações estruturais", "Fundamenty konstrukcyjne", "Konstrukční základy", "Фундамент несущей конструкции", "構造基礎", "구조 기초", "结构基础", "結構基礎"]),
    ("Structural Framing", ["Armazón estructural", "Ossature", "Skelettbau", "Telaio strutturale", "Quadro estrutural", "Ramy konstrukcyjne", "Konstrukční rámová konstrukce", "Каркас несущий", "構造フレーム", "구조 프레임", "结构框架", "結構構架"]),
    ("Structural Rebar", ["Armadura estructural", "Armature à béton", "Bewehrung", "Armatura strutturale", "Vergalhão estrutural", "Zbrojenie prętami", "Konstrukční výztuž", "Несущая арматура", "構造鉄筋", "구조 보강 철근", "结构钢筋", "結構鋼筋"]),
    ("Structural Stiffeners", ["Rigidizadores estructurales", "Raidisseurs", "Steifen", "Irrigidimenti strutturali", "Enrijecedores estruturais", "Usztywnienie konstrukcyjne", "Konstrukční výztuhy", "Ребра жесткости несущей конструкции", "構造スチフナ材", "구조 보강재", "结构加强筋", "結構加勁構件"]),
    ("Structural Trusses", ["Vigas de celosía estructurales", "Poutres à treillis", "Fachwerkbinder", "Travi reticolari strutturali", "Treliças estruturais", "Kratownice", "Konstrukční příhradové nosníky", "Фермы", "構造トラス", "구조 트러스", "结构桁架", "結構桁架"]),
    ("Toposolid", ["Sólido topográfico", "Solide topographique", "Geländemodell", "Solido topografico", "Sólido topográfico", "Bryła terenu", "Terénní útvar", "Топотело", "地形ソリッド", "지형 솔리드", "地形实体", "地形實體"]),
    ("Walls", ["Muros", "Murs", "Wände", "Muri", "Paredes", "Ściany", "Stěny", "Стены", "壁", "벽", "墙", "牆"]),
    ("Windows", ["Ventanas", "Fenêtres", "Fenster", "Finestre", "Janelas", "Okna", "Okna", "Окна", "窓", "창", "窗", "窗"]),
];
