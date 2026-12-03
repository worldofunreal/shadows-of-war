const lines: Record<string, { en: string[]; es: string[] }> = {
  City: {
    en: ["Settlement", "Classical City", "Town", "Civic Center", "Industrial District", "Capital", "Metropolis", "Megacity"],
    es: ["Asentamiento", "Ciudad clásica", "Pueblo", "Centro cívico", "Distrito industrial", "Capital", "Metrópolis", "Megaciudad"],
  },
  MilitaryCamp: {
    en: ["Military Camp", "Mobile Barracks", "Garrison", "Bastion", "Arsenal", "Missile Silo", "Missile Command", "MIRV Complex"],
    es: ["Campamento militar", "Cuartel móvil", "Guarnición", "Bastión", "Arsenal", "Silo de misiles", "Mando misilístico", "Complejo MIRV"],
  },
  Farm: {
    en: ["Farm", "Crop Field", "Medieval Farm", "Hacienda", "Agricultural District", "Agribusiness", "Solar Greenhouse", "Arcology Farm"],
    es: ["Granja", "Campo de cultivo", "Finca medieval", "Hacienda", "Distrito agrícola", "Agroindustria", "Invernadero solar", "Granja arcológica"],
  },
  Factory: {
    en: ["Workshop", "Mill", "Manufactory", "Foundry", "Factory", "Steelworks", "Industrial Complex", "Automated Plant"],
    es: ["Taller", "Molino", "Manufactura", "Fundición", "Fábrica", "Acerería", "Complejo industrial", "Planta automatizada"],
  },
  TradingPost: {
    en: ["Trading Post", "Market", "Blacksmith", "Merchant Plaza", "Wholesale Market", "Rail Terminal", "Logistics Center", "Logistics Core"],
    es: ["Puesto comercial", "Mercado", "Herrería", "Plaza mercantil", "Mercado mayorista", "Terminal ferroviaria", "Centro logístico", "Núcleo logístico"],
  },
  Tower: {
    en: ["Watchtower", "Classical Temple", "Stone Tower", "Keep", "Defense Station", "SAM Bastion", "SAM Battery", "SAM Sentinel"],
    es: ["Atalaya", "Templo clásico", "Torre de piedra", "Torreón", "Estación defensiva", "Bastión SAM", "Batería SAM", "Centinela SAM"],
  },
  Port: {
    en: ["Fishing Pier", "Trading Pier", "Classical Port", "Fortified Port", "Steam Port", "Industrial Shipyard", "Fleet Base", "Naval Command"],
    es: ["Muelle pesquero", "Muelle comercial", "Puerto clásico", "Puerto fortificado", "Puerto de vapor", "Astillero industrial", "Base de flota", "Mando naval"],
  },
  SAM: {
    en: ["SAM Battery I", "SAM Battery II", "SAM Battery III", "SAM Battery IV"],
    es: ["Batería SAM I", "Batería SAM II", "Batería SAM III", "Batería SAM IV"],
  },
  MissileSilo: {
    en: ["Missile Silo I", "Missile Silo II", "Missile Silo III", "Missile Silo IV"],
    es: ["Silo de misiles I", "Silo de misiles II", "Silo de misiles III", "Silo de misiles IV"],
  },
};

type BuildingKind = keyof typeof lines;

const localizedTiers: Record<string, Partial<Record<BuildingKind, string[]>>> = {
  ar: {
    City: ["مستوطنة", "مدينة كلاسيكية", "بلدة", "مركز مدني", "منطقة صناعية", "عاصمة", "حاضرة", "مدينة كبرى"],
    MilitaryCamp: ["معسكر عسكري", "ثكنة متنقلة", "حامية", "حصن", "ترسانة", "صومعة صواريخ", "قيادة الصواريخ", "مجمع MIRV"],
    Farm: ["مزرعة", "حقل زراعي", "مزرعة من العصور الوسطى", "ضيعة", "حي زراعي", "الصناعة الزراعية", "بيت زجاجي شمسي", "مزرعة بيئية"],
    Factory: ["ورشة", "طاحونة", "مصنع يدوي", "مسبك", "مصنع", "مصنع صلب", "مجمع صناعي", "مصنع مؤتمت"],
    TradingPost: ["مركز تجاري", "سوق", "حداد", "ساحة تجارية", "سوق جملة", "محطة قطارات", "مركز لوجستي", "نواة لوجستية"],
    Tower: ["برج مراقبة", "معبد كلاسيكي", "برج حجري", "برج قلعة", "محطة دفاع", "حصن SAM", "بطارية SAM", "حارس SAM"],
    Port: ["رصيف صيد", "رصيف تجاري", "ميناء كلاسيكي", "ميناء محصن", "ميناء بخاري", "حوض سفن صناعي", "قاعدة الأسطول", "قيادة بحرية"],
    SAM: ["بطارية SAM I", "بطارية SAM II", "بطارية SAM III", "بطارية SAM IV"],
    MissileSilo: ["صومعة صواريخ I", "صومعة صواريخ II", "صومعة صواريخ III", "صومعة صواريخ IV"],
  },
  de: {
    City: ["Siedlung", "Klassische Stadt", "Kleinstadt", "Stadtzentrum", "Industriebezirk", "Hauptstadt", "Metropole", "Megastadt"],
    MilitaryCamp: ["Militärlager", "Mobile Kaserne", "Garnison", "Bastion", "Arsenal", "Raketensilo", "Raketenkommando", "MIRV-Komplex"],
    Farm: ["Bauernhof", "Ackerfeld", "Mittelalterlicher Hof", "Landgut", "Agrarbezirk", "Agrarindustrie", "Solargewächshaus", "Arkologie-Farm"],
    Factory: ["Werkstatt", "Mühle", "Manufaktur", "Gießerei", "Fabrik", "Stahlwerk", "Industriekomplex", "Automatisiertes Werk"],
    TradingPost: ["Handelsposten", "Markt", "Schmiede", "Handelsplatz", "Großmarkt", "Bahnterminal", "Logistikzentrum", "Logistikkern"],
    Tower: ["Wachturm", "Klassischer Tempel", "Steinturm", "Bergfried", "Verteidigungsstation", "SAM-Bastion", "SAM-Batterie", "SAM-Sentinel"],
    Port: ["Fischersteg", "Handelskai", "Klassischer Hafen", "Festungshafen", "Dampfhafen", "Industrielle Werft", "Flottenstützpunkt", "Flottenkommando"],
    SAM: ["SAM-Batterie I", "SAM-Batterie II", "SAM-Batterie III", "SAM-Batterie IV"],
    MissileSilo: ["Raketensilo I", "Raketensilo II", "Raketensilo III", "Raketensilo IV"],
  },
  fil: {
    City: ["Pamayanan", "Klasikong Lungsod", "Bayan", "Sentro Sibil", "Distrito Industriyal", "Kabisera", "Kalakhang Lungsod", "Megasiyudad"],
    MilitaryCamp: ["Kampong Militar", "Mobile na Kuwartel", "Garnison", "Bastyon", "Arsenal", "Silo ng Misayl", "Utos ng Misayl", "Kompleks ng MIRV"],
    Farm: ["Sakahan", "Bukid ng Pananim", "Hasyenda Medieval", "Hasyenda", "Distrito ng Agrikultura", "Negosyong Agrikultural", "Solar na Greenhouse", "Arkolohiyang Sakahan"],
    Factory: ["Talyer", "Gilingan", "Manupaktura", "Pandayang Bakal", "Pabrika", "Gawaan ng Asero", "Kompleks na Industriyal", "Awtomatikong Planta"],
    TradingPost: ["Pamilihang Pangkalakalan", "Palengke", "Pandayan", "Plasa ng Mangangalakal", "Pakyawang Palengke", "Terminal ng Riles", "Sentro ng Lohistika", "Ubod ng Lohistika"],
    Tower: ["Tore ng Bantay", "Klasikong Templo", "Tore na Bato", "Muog", "Himpilan ng Depensa", "Bastyon ng SAM", "Bateryang SAM", "Bantay SAM"],
    Port: ["Pantalan ng Pangingisda", "Pantalan ng Kalakalan", "Daungang Klasiko", "Pinatibay na Daungan", "Daungan ng Singaw", "Pagawaan ng Barkong Industriyal", "Base ng Plota", "Punong-himpilan ng Hukbong-dagat"],
    SAM: ["Bateryang SAM I", "Bateryang SAM II", "Bateryang SAM III", "Bateryang SAM IV"],
    MissileSilo: ["Silo ng Misayl I", "Silo ng Misayl II", "Silo ng Misayl III", "Silo ng Misayl IV"],
  },
  fr: {
    City: ["Établissement", "Ville classique", "Bourg", "Centre civique", "Quartier industriel", "Capitale", "Métropole", "Mégapole"],
    MilitaryCamp: ["Camp militaire", "Caserne mobile", "Garnison", "Bastion", "Arsenal", "Silo de missiles", "Commandement des missiles", "Complexe MIRV"],
    Farm: ["Ferme", "Champ cultivé", "Ferme médiévale", "Hacienda", "Quartier agricole", "Agro-industrie", "Serre solaire", "Ferme arcologique"],
    Factory: ["Atelier", "Moulin", "Manufacture", "Fonderie", "Usine", "Aciérie", "Complexe industriel", "Usine automatisée"],
    TradingPost: ["Comptoir commercial", "Marché", "Forge", "Place marchande", "Marché de gros", "Terminal ferroviaire", "Centre logistique", "Noyau logistique"],
    Tower: ["Tour de guet", "Temple classique", "Tour de pierre", "Donjon", "Station défensive", "Bastion SAM", "Batterie SAM", "Sentinelle SAM"],
    Port: ["Jetée de pêche", "Quai marchand", "Port classique", "Port fortifié", "Port à vapeur", "Chantier naval industriel", "Base de flotte", "Commandement naval"],
    SAM: ["Batterie SAM I", "Batterie SAM II", "Batterie SAM III", "Batterie SAM IV"],
    MissileSilo: ["Silo de missiles I", "Silo de missiles II", "Silo de missiles III", "Silo de missiles IV"],
  },
  id: {
    City: ["Permukiman", "Kota Klasik", "Kota kecil", "Pusat Kota", "Distrik Industri", "Ibu kota", "Metropolis", "Megakota"],
    MilitaryCamp: ["Kamp Militer", "Barak Bergerak", "Garnisun", "Bastion", "Gudang Senjata", "Silo Rudal", "Komando Rudal", "Kompleks MIRV"],
    Farm: ["Ladang", "Ladang Tanaman", "Ladang Abad Pertengahan", "Perkebunan", "Distrik Pertanian", "Agroindustri", "Rumah Kaca Surya", "Pertanian Arkologi"],
    Factory: ["Bengkel", "Penggilingan", "Manufaktur", "Pengecoran", "Pabrik", "Pabrik Baja", "Kompleks Industri", "Pabrik Otomatis"],
    TradingPost: ["Pos Dagang", "Pasar", "Pandai Besi", "Alun-alun Dagang", "Pasar Grosir", "Terminal Kereta", "Pusat Logistik", "Inti Logistik"],
    Tower: ["Menara Pengawas", "Kuil Klasik", "Menara Batu", "Benteng Dalam", "Pos Pertahanan", "Bastion SAM", "Baterai SAM", "Sentinel SAM"],
    Port: ["Dermaga Nelayan", "Dermaga Dagang", "Pelabuhan Klasik", "Pelabuhan Berbenteng", "Pelabuhan Uap", "Galangan Industri", "Pangkalan Armada", "Komando Angkatan Laut"],
    SAM: ["Baterai SAM I", "Baterai SAM II", "Baterai SAM III", "Baterai SAM IV"],
    MissileSilo: ["Silo Rudal I", "Silo Rudal II", "Silo Rudal III", "Silo Rudal IV"],
  },
  it: {
    City: ["Insediamento", "Città classica", "Borgo", "Centro civico", "Distretto industriale", "Capitale", "Metropoli", "Megalopoli"],
    MilitaryCamp: ["Campo militare", "Caserma mobile", "Guarnigione", "Bastione", "Arsenale", "Silo missilistico", "Comando missilistico", "Complesso MIRV"],
    Farm: ["Fattoria", "Campo coltivato", "Fattoria medievale", "Tenuta", "Distretto agricolo", "Agroindustria", "Serra solare", "Fattoria arcologica"],
    Factory: ["Bottega", "Mulino", "Manifattura", "Fonderia", "Fabbrica", "Acciaieria", "Complesso industriale", "Impianto automatizzato"],
    TradingPost: ["Avamposto commerciale", "Mercato", "Fucina", "Piazza mercantile", "Mercato all'ingrosso", "Terminal ferroviario", "Centro logistico", "Nucleo logistico"],
    Tower: ["Torre di vedetta", "Tempio classico", "Torre di pietra", "Mastio", "Stazione difensiva", "Bastione SAM", "Batteria SAM", "Sentinella SAM"],
    Port: ["Molo da pesca", "Molo commerciale", "Porto classico", "Porto fortificato", "Porto a vapore", "Cantiere industriale", "Base della flotta", "Comando navale"],
    SAM: ["Batteria SAM I", "Batteria SAM II", "Batteria SAM III", "Batteria SAM IV"],
    MissileSilo: ["Silo missilistico I", "Silo missilistico II", "Silo missilistico III", "Silo missilistico IV"],
  },
  ja: {
    City: ["集落", "古典都市", "町", "市民センター", "工業地区", "首都", "大都市", "メガシティ"],
    MilitaryCamp: ["軍事キャンプ", "移動兵舎", "守備隊", "砦", "兵器廠", "ミサイルサイロ", "ミサイル司令部", "MIRV複合施設"],
    Farm: ["農場", "作物畑", "中世農場", "荘園", "農業地区", "アグリビジネス", "太陽光温室", "アコロジー農場"],
    Factory: ["工房", "製粉所", "マニュファクチュア", "鋳造所", "工場", "製鉄所", "工業コンビナート", "自動化工場"],
    TradingPost: ["交易所", "市場", "鍛冶場", "商業広場", "卸売市場", "鉄道ターミナル", "物流センター", "物流中枢"],
    Tower: ["見張り台", "古典神殿", "石塔", "天守", "防衛施設", "SAM堡塁", "SAM砲台", "センチネルSAM"],
    Port: ["漁港桟橋", "交易桟橋", "古典港", "要塞港", "蒸気港", "工業造船所", "艦隊基地", "艦隊司令部"],
    SAM: ["SAM砲台 I", "SAM砲台 II", "SAM砲台 III", "SAM砲台 IV"],
    MissileSilo: ["ミサイルサイロ I", "ミサイルサイロ II", "ミサイルサイロ III", "ミサイルサイロ IV"],
  },
  ko: {
    City: ["정착지", "고전 도시", "마을", "시민 회관", "산업 지구", "수도", "대도시", "메가시티"],
    MilitaryCamp: ["군사 캠프", "기동 병영", "주둔지", "보루", "병기창", "미사일 사일로", "미사일 사령부", "MIRV 단지"],
    Farm: ["농장", "작물 밭", "중세 농장", "대농장", "농업 지구", "농업 산업", "태양광 온실", "아콜로지 농장"],
    Factory: ["공방", "방앗간", "매뉴팩처", "주조소", "공장", "제철소", "산업 단지", "자동화 공장"],
    TradingPost: ["교역소", "시장", "대장간", "상업 광장", "도매 시장", "철도 터미널", "물류 센터", "물류 핵"],
    Tower: ["감시탑", "고전 신전", "석탑", "성루", "방어 기지", "SAM 보루", "SAM 포대", "센티널 SAM"],
    Port: ["어업 부두", "교역 부두", "고전 항구", "요새 항구", "증기 항구", "산업 조선소", "함대 기지", "함대 사령부"],
    SAM: ["SAM 포대 I", "SAM 포대 II", "SAM 포대 III", "SAM 포대 IV"],
    MissileSilo: ["미사일 사일로 I", "미사일 사일로 II", "미사일 사일로 III", "미사일 사일로 IV"],
  },
  "pt-br": {
    City: ["Povoado", "Cidade Clássica", "Vila", "Centro Cívico", "Distrito Industrial", "Capital", "Metrópole", "Megacidade"],
    MilitaryCamp: ["Acampamento Militar", "Quartel Móvel", "Guarnição", "Bastião", "Arsenal", "Silo de Mísseis", "Comando de Mísseis", "Complexo MIRV"],
    Farm: ["Fazenda", "Campo de Cultivo", "Fazenda Medieval", "Herdade", "Distrito Agrícola", "Agroindústria", "Estufa Solar", "Fazenda Arcológica"],
    Factory: ["Oficina", "Moinho", "Manufatura", "Fundição", "Fábrica", "Siderúrgica", "Complexo Industrial", "Planta Automatizada"],
    TradingPost: ["Entreposto Comercial", "Mercado", "Ferraria", "Praça Mercantil", "Mercado Atacadista", "Terminal Ferroviário", "Centro Logístico", "Núcleo Logístico"],
    Tower: ["Torre de Vigia", "Templo Clássico", "Torre de Pedra", "Fortaleza", "Estação de Defesa", "Bastião SAM", "Bateria SAM", "Sentinela SAM"],
    Port: ["Cais de Pesca", "Cais Comercial", "Porto Clássico", "Porto Fortificado", "Porto a Vapor", "Estaleiro Industrial", "Base da Frota", "Comando Naval"],
    SAM: ["Bateria SAM I", "Bateria SAM II", "Bateria SAM III", "Bateria SAM IV"],
    MissileSilo: ["Silo de Mísseis I", "Silo de Mísseis II", "Silo de Mísseis III", "Silo de Mísseis IV"],
  },
  ru: {
    City: ["Поселение", "Классический город", "Городок", "Гражданский центр", "Промышленный район", "Столица", "Мегаполис", "Мегагород"],
    MilitaryCamp: ["Военный лагерь", "Мобильные казармы", "Гарнизон", "Бастион", "Арсенал", "Ракетная шахта", "Ракетное командование", "Комплекс MIRV"],
    Farm: ["Ферма", "Поле", "Средневековая ферма", "Поместье", "Агрорайон", "Агропром", "Солнечная теплица", "Аркологическая ферма"],
    Factory: ["Мастерская", "Мельница", "Мануфактура", "Литейная", "Завод", "Сталелитейный завод", "Промышленный комплекс", "Автоматизированный завод"],
    TradingPost: ["Торговый пост", "Рынок", "Кузница", "Торговая площадь", "Оптовый рынок", "Железнодорожный терминал", "Логистический центр", "Логистическое ядро"],
    Tower: ["Сторожевая башня", "Классический храм", "Каменная башня", "Донжон", "Оборонительная станция", "Бастион SAM", "Батарея SAM", "Часовой SAM"],
    Port: ["Рыбацкий причал", "Торговый причал", "Классический порт", "Укреплённый порт", "Паровой порт", "Промышленная верфь", "База флота", "Морское командование"],
    SAM: ["Батарея SAM I", "Батарея SAM II", "Батарея SAM III", "Батарея SAM IV"],
    MissileSilo: ["Ракетная шахта I", "Ракетная шахта II", "Ракетная шахта III", "Ракетная шахта IV"],
  },
  tr: {
    City: ["Yerleşim", "Klasik Şehir", "Kasaba", "Kent Merkezi", "Sanayi Bölgesi", "Başkent", "Metropol", "Mega Şehir"],
    MilitaryCamp: ["Askerî Kamp", "Mobil Kışla", "Garnizon", "Burç", "Cephanelik", "Füze Silosu", "Füze Komutanlığı", "MIRV Kompleksi"],
    Farm: ["Çiftlik", "Ekin Tarlası", "Orta Çağ Çiftliği", "Malikane", "Tarım Bölgesi", "Tarım Sanayisi", "Güneş Serası", "Arkolojik Çiftlik"],
    Factory: ["Atölye", "Değirmen", "Manifaktür", "Dökümhane", "Fabrika", "Çelikhane", "Sanayi Kompleksi", "Otomatik Tesis"],
    TradingPost: ["Ticaret Karakolu", "Pazar", "Demirci", "Ticaret Meydanı", "Toptan Pazarı", "Demiryolu Terminali", "Lojistik Merkezi", "Lojistik Çekirdeği"],
    Tower: ["Gözetleme Kulesi", "Klasik Tapınak", "Taş Kule", "İç Kale", "Savunma İstasyonu", "SAM Tabyası", "SAM Bataryası", "SAM Nöbetçisi"],
    Port: ["Balıkçı İskelesi", "Ticaret İskelesi", "Klasik Liman", "Tahkimli Liman", "Buharlı Liman", "Sanayi Tersanesi", "Filo Üssü", "Deniz Komutanlığı"],
    SAM: ["SAM Bataryası I", "SAM Bataryası II", "SAM Bataryası III", "SAM Bataryası IV"],
    MissileSilo: ["Füze Silosu I", "Füze Silosu II", "Füze Silosu III", "Füze Silosu IV"],
  },
  vi: {
    City: ["Khu định cư", "Thành phố cổ điển", "Thị trấn", "Trung tâm dân sự", "Khu công nghiệp", "Thủ đô", "Đô thị lớn", "Siêu đô thị"],
    MilitaryCamp: ["Trại quân sự", "Doanh trại cơ động", "Đồn trú", "Pháo đài", "Kho vũ khí", "Hầm tên lửa", "Bộ chỉ huy tên lửa", "Tổ hợp MIRV"],
    Farm: ["Nông trại", "Cánh đồng", "Nông trại trung cổ", "Trang viên", "Khu nông nghiệp", "Công nghiệp nông nghiệp", "Nhà kính năng lượng mặt trời", "Nông trại sinh thái"],
    Factory: ["Xưởng thủ công", "Cối xay", "Công xưởng", "Xưởng đúc", "Nhà máy", "Nhà máy thép", "Khu công nghiệp", "Nhà máy tự động"],
    TradingPost: ["Trạm giao thương", "Chợ", "Lò rèn", "Quảng trường thương mại", "Chợ bán buôn", "Ga đường sắt", "Trung tâm hậu cần", "Lõi hậu cần"],
    Tower: ["Tháp canh", "Đền cổ điển", "Tháp đá", "Tháp thành", "Trạm phòng thủ", "Pháo đài SAM", "Trận địa SAM", "SAM canh gác"],
    Port: ["Cầu cá", "Cầu cảng thương mại", "Cảng cổ điển", "Cảng kiên cố", "Cảng hơi nước", "Xưởng đóng tàu công nghiệp", "Căn cứ hạm đội", "Bộ chỉ huy hải quân"],
    SAM: ["Trận địa SAM I", "Trận địa SAM II", "Trận địa SAM III", "Trận địa SAM IV"],
    MissileSilo: ["Hầm tên lửa I", "Hầm tên lửa II", "Hầm tên lửa III", "Hầm tên lửa IV"],
  },
  "zh-cn": {
    City: ["定居点", "古典城市", "城镇", "市政中心", "工业区", "首都", "大都会", "特大城市"],
    MilitaryCamp: ["军事营地", "机动兵营", "驻军营地", "堡垒", "军械库", "导弹发射井", "导弹司令部", "MIRV综合体"],
    Farm: ["农场", "农田", "中世纪农场", "庄园", "农业区", "农业产业", "太阳能温室", "生态建筑农场"],
    Factory: ["作坊", "磨坊", "手工工场", "铸造厂", "工厂", "钢铁厂", "工业综合体", "自动化工厂"],
    TradingPost: ["贸易站", "市场", "铁匠铺", "商贸广场", "批发市场", "铁路终点站", "物流中心", "物流核心"],
    Tower: ["瞭望塔", "古典神庙", "石塔", "主堡", "防御站", "SAM堡垒", "SAM炮台", "哨卫SAM"],
    Port: ["渔业码头", "贸易码头", "古典港口", "设防港口", "蒸汽港", "工业船厂", "舰队基地", "海军司令部"],
    SAM: ["SAM防空炮台 I", "SAM防空炮台 II", "SAM防空炮台 III", "SAM防空炮台 IV"],
    MissileSilo: ["导弹发射井 I", "导弹发射井 II", "导弹发射井 III", "导弹发射井 IV"],
  },
};

export type FoundationCardCopy = {
  title: string;
  badge: string;
  body: string;
};

export type CodexCopy = {
  eyebrow: string;
  allLines: string;
  coreAnchor: string;
  cityDistrict: string;
  coastalOnly: string;
  cartStopBonus: string;
  foundationsHeading: string;
  tilesUnit: string;
  secondsUnit: string;
  perKindUnit: string;
  samUnlock: string;
  districtCapUnlock: string;
  placementCity: string;
  placementDistrict: string;
  placementCoastal: string;
  sameGoldTooltip: string;
  investedShort: string;
  maxLevel: string;
  roleTagCoastal: string;
  roleTagSam: string;
  roleTagNukes: string;
  roleTagFactory: string;
  foundations: {
    cities: FoundationCardCopy;
    districts: FoundationCardCopy;
    trade: FoundationCardCopy;
    evolutions: FoundationCardCopy;
  };
};

type PageLocale = {
  roles: Partial<Record<BuildingKind, string>>;
  eras: string[];
  stats: Record<string, string>;
  intro: string;
  note: string;
  level: string;
  era: string;
  build: string;
  upgrade: string;
  invested: string;
  thisLevel: string;
  sameGold: string;
  immediate: string;
  route: string;
  railway: string;
  nav: string;
  codex: CodexCopy;
};

const enCodex: CodexCopy = {
  eyebrow: "Strategic Codex",
  allLines: "All Structures",
  coreAnchor: "Core Anchor",
  cityDistrict: "City District",
  coastalOnly: "Coastal Only",
  cartStopBonus: "Cart Stop Bonus",
  foundationsHeading: "City & District Foundations",
  tilesUnit: "tiles",
  secondsUnit: "s",
  perKindUnit: "/ kind",
  samUnlock: "SAM Anti-Missile",
  districtCapUnlock: "{n}× Districts / kind",
  placementCity: "{citySpacing} tiles from own Cities",
  placementDistrict: "Inside City · Lv ≤ City · no per-kind cap",
  placementCoastal: "Coastal inside City · Lv ≤ City · no per-kind cap",
  sameGoldTooltip: "Same budget as building {n} new N1 structures.",
  investedShort: "Total",
  maxLevel: "Max N8",
  roleTagCoastal: "Coastal",
  roleTagSam: "SAM N6+",
  roleTagNukes: "Nukes N6–8",
  roleTagFactory: "Steady gold",
  foundations: {
    cities: {
      title: "Cities & Territory Radius",
      badge: "{baseRadius}–{maxRadius} tiles",
      body: "Found Cities on your land at least {citySpacing} tiles from your other Cities. Upgrading adds +{radiusStep} tiles of build radius per level, core troop capacity, and instant reinforcements. New Cities start two levels below your highest active City, with a minimum of Lv1.",
    },
    districts: {
      title: "Districts, Grouping & Capture",
      badge: "No per-kind cap",
      body: "Build 6 specialized Districts freely inside an owned City's radius. Every nearby district joins its nearest covering City, with no per-kind cap; District Lv ≤ City Lv still applies. Cities and districts occupy separate tiles.",
    },
    trade: {
      title: "Connected Cart & Rail Trade",
      badge: "25%–150% stop",
      body: "Trading Posts send carts along connected routes. Each stop on the outward trip pays gold to its building owner according to the stop bonus. The originating Trading Post earns its bonus when the cart returns.",
    },
    evolutions: {
      title: "Era Pivots & Superweapons",
      badge: "N6–N8 unlocks",
      body: "8 eras, one per level: the first player to finish an era's building opens it for everyone, and each player picks one of 3 cards. Structures also transform: Trading Posts lay Railways (N6), Defense Towers activate SAM anti-missile interception from N6 with their own, wider radius, and Military Camps unlock Atomic (N6), Hydrogen (N7), and MIRV (N8).",
    },
  },
};

const esCodex: CodexCopy = {
  eyebrow: "Códice estratégico",
  allLines: "Todos",
  coreAnchor: "Núcleo central",
  cityDistrict: "Distrito urbano",
  coastalOnly: "Solo costa",
  cartStopBonus: "Bono de parada",
  foundationsHeading: "Fundamentos de Ciudades y Distritos",
  tilesUnit: "casillas",
  secondsUnit: "s",
  perKindUnit: "/ tipo",
  samUnlock: "SAM antimisil",
  districtCapUnlock: "{n}× Distritos / tipo",
  placementCity: "A {citySpacing} casillas de tus Ciudades",
  placementDistrict: "En Ciudad · Nv ≤ Ciudad · sin límite por tipo",
  placementCoastal: "Costa en Ciudad · Nv ≤ Ciudad · sin límite por tipo",
  sameGoldTooltip: "El costo equivale a construir {n} estructuras N1 nuevas.",
  investedShort: "Total",
  maxLevel: "Máx. N8",
  roleTagCoastal: "Costero",
  roleTagSam: "SAM N6+",
  roleTagNukes: "Nucleares N6–8",
  roleTagFactory: "Oro fijo",
  foundations: {
    cities: {
      title: "Ciudades y radio de control",
      badge: "{baseRadius}–{maxRadius} casillas",
      body: "Funda Ciudades en terreno propio a un mínimo de {citySpacing} casillas de tus otras Ciudades. Cada mejora añade +{radiusStep} casillas de construcción, máxima capacidad de tropas y refuerzos inmediatos. Las Ciudades nuevas empiezan dos niveles por debajo de tu Ciudad activa de mayor nivel, con un mínimo de Nv1.",
    },
    districts: {
      title: "Distritos, agrupación y conquista",
      badge: "Sin límite por tipo",
      body: "Construye los 6 Distritos libremente dentro del radio de una Ciudad propia. Cada edificio cercano se agrupa en la Ciudad que lo cubre más cercana, sin límite por tipo; sigue aplicando Nivel del distrito ≤ Nivel de la Ciudad. Cada casilla se conquista por separado.",
    },
    trade: {
      title: "Red conectada de carretas y rieles",
      badge: "25%–150% parada",
      body: "Los Puestos comerciales envían carretas por rutas conectadas. En la ida, cada parada paga oro al dueño del edificio según su bono. El Puesto de origen cobra su bono al regreso.",
    },
    evolutions: {
      title: "Saltos de era y superarmas",
      badge: "Desbloqueos N6–N8",
      body: "8 eras, una por nivel: el primero en terminar el edificio de una era la abre para todos, y cada jugador elige 1 de 3 cartas. Además, los edificios cambian de rol: el Puesto comercial tiende ferrocarril (N6), la Torre activa defensa antimisil SAM desde N6 con un radio propio más amplio, y el Campamento Militar desbloquea Atómica (N6), Hidrógeno (N7) y MIRV (N8).",
    },
  },
};

function makeCodex(partial: Partial<Omit<CodexCopy, "foundations">> & {
  foundations?: Partial<CodexCopy["foundations"]>;
}): CodexCopy {
  return {
    ...enCodex,
    ...partial,
    foundations: {
      cities: partial.foundations?.cities ?? enCodex.foundations.cities,
      districts: partial.foundations?.districts ?? enCodex.foundations.districts,
      trade: partial.foundations?.trade ?? enCodex.foundations.trade,
      evolutions: partial.foundations?.evolutions ?? enCodex.foundations.evolutions,
    },
  };
}

const pageLocales: Record<string, PageLocale> = {
  en: {
    roles: {
      City: "Primary troop housing, build radius (+2 tiles/lv), instant upgrade reinforcements, and district level cap.",
      Farm: "Population: steady troop output and a large troop capacity, a quarter of a same-level City's.",
      Factory: "Steady gold every second, anywhere: no coast or routes needed. The highest constant gold income.",
      TradingPost: "Sends carts along connected routes. Every stop pays gold that grows with the post's level and route length. Rail Hub at N6+.",
      Port: "Warships, fleet capacity, ship repair, global maritime speed, and top coastal cart trade bonuses.",
      Tower: "Area troop defense, capture resistance, and automatic SAM anti-missile interception from N6+ with its own, wider radius.",
      MilitaryCamp: "Peak troop production, housing, faster land conquest, and nuclear launches (Atom N6, Hydrogen N7, MIRV N8).",
      SAM: "Automatic interception of incoming nuclear weapons.",
      MissileSilo: "Launch capacity for atomic, hydrogen and MIRV weapons.",
    },
    eras: ["Ancient", "Classical", "Medieval", "Renaissance", "Industrial", "Atomic", "Modern", "Futurist"],
    stats: {
      reserve: "max troops",
      troops: "troops/s",
      gold: "gold/s",
      radius: "build radius",
      district_limit: "districts/kind",
      reinforcements: "reinforcements",
      capture: "conquest speed",
      travel: "route speed",
      range: "defense range",
      resistance: "capture resist",
      defense: "loss reduction",
      fleet: "fleet slots",
      docks: "active boats",
      repair: "hull repair/s",
      speed: "maritime speed",
      charges: "ordnance salvos",
      fire_rate: "interceptors/min",
      build_time: "build time",
    },
    intro: "Found Cities across the map to claim territory, then specialize each urban radius with 6 Districts linked into one connected trade and war economy.",
    note: "Values show single-structure prices, build times, cumulative totals at Normal speed, and upgrade deltas added at each tier.",
    level: "Level", era: "Era", build: "Build", upgrade: "Upgrade", invested: "invested", thisLevel: "this level", sameGold: "Same budget", immediate: "Instant troops",
    route: "Connected land routes from N1", railway: "Railways unlock at N6", nav: "Building lines",
    codex: enCodex,
  },
  es: {
    roles: {
      City: "Máximo alojamiento de tropas, radio de construcción (+2 casillas/nv), refuerzos al mejorar y límite de nivel para distritos.",
      Farm: "Población: produce tropas y suma un cuarto del tope de tropas de una Ciudad de su nivel.",
      Factory: "Oro fijo cada segundo, en cualquier lugar: sin costa ni rutas. El ingreso de oro constante más alto.",
      TradingPost: "Envía carretas por rutas conectadas. Cada parada paga oro que crece con el nivel del puesto y el largo de la ruta. Ferrocarril desde N6.",
      Port: "Buques de guerra, flota simultánea, reparación naval, velocidad marítima global y gran bono a carretas.",
      Tower: "Defensa de área y resistencia a captura; desde N6+ activa intercepción antimisil SAM con un radio propio más amplio.",
      MilitaryCamp: "Máxima producción de tropas, alojamiento, velocidad de conquista y lanzamientos nucleares (Atómica N6, Hidrógeno N7, MIRV N8).",
      SAM: "Intercepción automática de armas nucleares entrantes.",
      MissileSilo: "Capacidad para lanzar armas atómicas, de hidrógeno y MIRV.",
    },
    eras: ["Antigua", "Clásica", "Medieval", "Renacimiento", "Industrial", "Atómica", "Moderna", "Futurista"],
    stats: {
      reserve: "tropas máx.",
      troops: "tropas/s",
      gold: "oro/s",
      radius: "radio urbano",
      district_limit: "distritos/tipo",
      reinforcements: "refuerzos",
      capture: "vel. conquista",
      travel: "vel. de ruta",
      range: "alcance",
      resistance: "resist. captura",
      defense: "reducción bajas",
      fleet: "plazas flota",
      docks: "barcos simult.",
      repair: "reparación/s",
      speed: "vel. marítima",
      charges: "cargas",
      fire_rate: "interceptores/min",
      build_time: "tiempo",
    },
    intro: "Funda Ciudades para expandir tu dominio y especializa su radio con 6 Distritos conectados a una red viva de caminos, ferrocarriles y comercio.",
    note: "Los precios muestran el costo por estructura a velocidad Normal, tiempo de obra, total acumulado y la mejora neta de cada nivel.",
    level: "Nivel", era: "Era", build: "Construir", upgrade: "Mejorar", invested: "invertido", thisLevel: "este nivel", sameGold: "Mismo oro", immediate: "Refuerzo inmediato",
    route: "Rutas terrestres conectadas desde N1", railway: "Ferrocarriles en N6", nav: "Líneas de edificios",
    codex: esCodex,
  },
  ar: {
    roles: {
      City: "سعة القوات الأساسية ونطاق البناء (+2 خانة/مستوى) وتعزيزات الترقية وسقف مستوى المقاطعات.",
      Farm: "السكان: إنتاج ثابت للقوات وسعة كبيرة تعادل ربع سعة مدينة من المستوى نفسه.",
      Factory: "ذهب ثابت كل ثانية في أي مكان: لا يحتاج ساحلًا ولا طرقًا. أعلى دخل ذهب ثابت.",
      TradingPost: "يرسل العربات عبر الطرق المتصلة. كل محطة تدفع ذهبًا يزداد مع مستوى المركز وطول الطريق. سكك حديدية من المستوى 6.",
      Port: "سفن حربية وسعة الأسطول وإصلاح السفن وسرعة بحرية شاملة ومكافأة قوافل عالية.",
      Tower: "دفاع المنطقة ومقاومة الاستيلاء؛ يفعل اعتراض SAM المضاد للصواريخ من المستوى 6+ بمدى خاص أوسع.",
      MilitaryCamp: "أعلى إنتاج للقوات وسرعة فتح بري وإطلاق نووي من المستوى 6+ (ذرية N6، هيدروجين N7، MIRV N8).",
      SAM: "اعتراض تلقائي للأسلحة النووية القادمة.",
      MissileSilo: "إطلاق الأسلحة الذرية والهيدروجينية وMIRV.",
    },
    eras: ["القديمة", "الكلاسيكية", "العصور الوسطى", "النهضة", "الصناعية", "الذرية", "الحديثة", "المستقبلية"],
    stats: {
      reserve: "أقصى قوات", troops: "قوات/ث", gold: "ذهب/ث", radius: "نطاق البناء", district_limit: "مقاطعة/نوع",
      reinforcements: "تعزيزات", capture: "سرعة الاستيلاء", travel: "سرعة القافلة",
      range: "المدى", resistance: "مقاومة الاستيلاء", defense: "تقليل الخسائر", fleet: "سعة الأسطول",
      docks: "سفن متزامنة", repair: "إصلاح/ث", speed: "سرعة بحرية", charges: "شحنات", fire_rate: "اعتراض/دقيقة", build_time: "المدة",
    },
    intro: "أسس المدن للسيطرة على الأراضي، ثم ابنِ 6 مقاطعات داخل نطاقها متصلة بشبكة طرق وسكك حديدية وتجارة حية.",
    note: "الأسعار لمبنى واحد بالسرعة العادية: تكلفة الإنشاء والترقية والوقت والإجمالي التراكمي.",
    level: "المستوى", era: "العصر", build: "إنشاء", upgrade: "ترقية", invested: "الإجمالي", thisLevel: "هذا المستوى", sameGold: "بنفس الميزانية", immediate: "تعزيز فوري",
    route: "شبكة طرق متصلة من N1", railway: "سكك الحديد عند N6", nav: "خطوط المباني",
    codex: makeCodex({
      eyebrow: "الموسوعة الاستراتيجية", allLines: "الكل", coreAnchor: "النواة الأساسية", cityDistrict: "مقاطعة حضرية", coastalOnly: "ساحلي فقط",
      cartStopBonus: "مكافأة توقف القافلة", foundationsHeading: "أسس المدن والمقاطعات", tilesUnit: "خانات", secondsUnit: "ث", perKindUnit: "/ نوع", samUnlock: "دفاع SAM", districtCapUnlock: "{n}× مقاطعة / نوع",
    }),
  },
  de: {
    roles: {
      City: "Primäre Truppenkapazität, Bauradius (+2 Felder/Stufe), Sofortverstärkung und Stufenlimit für Bezirke.",
      Farm: "Bevölkerung: stetige Truppenproduktion und große Truppenkapazität, ein Viertel einer Stadt gleicher Stufe.",
      Factory: "Stetiges Gold jede Sekunde, überall: ohne Küste oder Routen. Das höchste konstante Goldeinkommen.",
      TradingPost: "Schickt Wagen über verbundene Routen. Jeder Halt zahlt Gold, das mit Stufe und Routenlänge wächst. Bahnknoten ab N6.",
      Port: "Kriegsschiffe, Flottenkapazität, Reparatur, globales Seetempo und hoher Karawanen-Bonus.",
      Tower: "Gebietsverteidigung und Eroberungsschutz; aktiviert ab N6+ SAM-Raketenabwehr mit eigenem, größerem Radius.",
      MilitaryCamp: "Maximale Truppenproduktion, Unterkünfte, Eroberungstempo und Atomwaffen (Atom N6, Wasserstoff N7, MIRV N8).",
      SAM: "Automatisches Abfangen eingehender Atomwaffen.",
      MissileSilo: "Startkapazität für Atom-, Wasserstoff- und MIRV-Waffen.",
    },
    eras: ["Antike", "Klassik", "Mittelalter", "Renaissance", "Industriezeitalter", "Atomzeitalter", "Moderne", "Zukunft"],
    stats: {
      reserve: "max. Truppen", troops: "Truppen/s", gold: "Gold/s", radius: "Bauradius", district_limit: "Bezirke/Typ",
      reinforcements: "Verstärkung", capture: "Eroberungstempo", travel: "Routentempo",
      range: "Reichweite", resistance: "Eroberungsschutz", defense: "Schadensreduktion", fleet: "Flottenplätze",
      docks: "Boote zugleich", repair: "Reparatur/s", speed: "Seegeschwindigkeit", charges: "Salven", fire_rate: "Abfang/min", build_time: "Bauzeit",
    },
    intro: "Gründe Städte als Kernanker und errichte bis zu 6 spezialisierte Bezirke innerhalb ihres wachsenden Radius an einem verbundenen Straßen- und Schienennetz.",
    note: "Preise und Bauzeiten gelten für ein Gebäude bei Normaltempo inklusive Gesamtkosten und Stufenzuwachs.",
    level: "Stufe", era: "Zeitalter", build: "Bau", upgrade: "Ausbau", invested: "Gesamt", thisLevel: "diese Stufe", sameGold: "Gleiches Budget", immediate: "Soforttruppen",
    route: "Verbundene Landrouten ab N1", railway: "Eisenbahn ab N6", nav: "Gebäudelinien",
    codex: makeCodex({
      eyebrow: "Strategischer Kodex", allLines: "Alle Gebäude", coreAnchor: "Stadtzentrum", cityDistrict: "Stadtbezirk", coastalOnly: "Nur Küste",
      cartStopBonus: "Karawanen-Stopp-Bonus", foundationsHeading: "Stadt- & Bezirksregeln", tilesUnit: "Felder", secondsUnit: "s", perKindUnit: "/ Typ", samUnlock: "SAM-Abwehr", districtCapUnlock: "{n}× Bezirke / Typ",
    }),
  },
  fil: {
    roles: {
      City: "Pangunahing tirahan ng tropa, lawak ng tayuan (+2 tile/ant.), agarang dagdag-tropa, at hangganan ng antas ng distrito.",
      Farm: "Populasyon: tuloy-tuloy na tropa at malaking kapasidad, sangkapat ng isang Lungsod na kapareho ang antas.",
      Factory: "Tuloy-tuloy na ginto bawat segundo kahit saan: walang baybayin o ruta. Pinakamataas na tuloy-tuloy na kita.",
      TradingPost: "Nagpapadala ng kariton sa magkakaugnay na ruta. Bawat hinto ay nagbabayad ng gintong lumalaki sa antas at haba ng ruta. Riles mula N6.",
      Port: "Bapor pandigma, puwesto ng plota, pagkumpuni, pandaigdigang bilis sa dagat, at mataas na bonus sa kariton.",
      Tower: "Depensa ng lugar at panlaban sa pagsakop; nagbubukas ng SAM anti-missile sa N6+ na may sariling mas malawak na saklaw.",
      MilitaryCamp: "Pinakamataas na produksyon ng tropa, bilis ng pagsakop, at paglulunsad ng nuklear (Atom N6, Hydrogen N7, MIRV N8).",
      SAM: "Awtomatikong pagsabat sa paparating na sandatang nuklear.",
      MissileSilo: "Kakayahang maglunsad ng atomic, hydrogen at MIRV.",
    },
    eras: ["Sinauna", "Klasiko", "Gitnang Panahon", "Renasimyento", "Industriyal", "Atomiko", "Moderno", "Panghinaharap"],
    stats: {
      reserve: "max na tropa", troops: "tropa/s", gold: "ginto/s", radius: "saklaw ng tayo", district_limit: "distrito/uri",
      reinforcements: "dagdag-tropa", capture: "bilis ng sakop", travel: "bilis ng ruta",
      range: "saklaw ng depensa", resistance: "panlaban sa sakop", defense: "bawas sa talo", fleet: "puwesto ng plota",
      docks: "sabayang bangka", repair: "kumpuni/s", speed: "bilis sa dagat", charges: "salba", fire_rate: "sabat/min", build_time: "oras",
    },
    intro: "Magtayo ng mga Lungsod sa mapa at punuin ang lumalawak nilang saklaw ng 6 Distrito na nakakonekta sa kalsada, riles, at kalakalan.",
    note: "Ipinapakita ang presyo bawat gusali sa Normal na bilis, tagal ng pagtatayo, kabuuang nagastos, at dagdag sa bawat antas.",
    level: "Antas", era: "Panahon", build: "Gawa", upgrade: "Upgrade", invested: "kabuuan", thisLevel: "sa antas na ito", sameGold: "Parehong badyet", immediate: "Agarang tropa",
    route: "Konektadong rutang lupa mula N1", railway: "Riles ng tren sa N6", nav: "Mga linya ng gusali",
    codex: makeCodex({
      eyebrow: "Estratehikong Kodigo", allLines: "Lahat ng Gusali", coreAnchor: "Punong Lungsod", cityDistrict: "Distrito ng Lungsod", coastalOnly: "Pampang Lamang",
      cartStopBonus: "Bonus sa Hinto ng Kariton", foundationsHeading: "Pundasyon ng Lungsod at Distrito", tilesUnit: "tile", secondsUnit: "s", perKindUnit: "/ uri", samUnlock: "Depensang SAM", districtCapUnlock: "{n}× Distrito / uri",
    }),
  },
  fr: {
    roles: {
      City: "Logement principal, rayon de construction (+2 cases/nv), renforts d’amélioration et plafond de niveau des quartiers.",
      Farm: "Population : production de troupes régulière et grande capacité, un quart de celle d’une Ville de même niveau.",
      Factory: "Or constant chaque seconde, partout : ni côte ni route nécessaires. Le plus haut revenu d’or constant.",
      TradingPost: "Envoie des charrettes sur les routes connectées. Chaque arrêt paie un or qui croît avec le niveau et la longueur de la route. Rail dès N6.",
      Port: "Navires de guerre, capacité de flotte, réparation, vitesse maritime globale et fort bonus de convoi.",
      Tower: "Défense de zone et résistance à la capture ; active l’interception antimissile SAM dès le N6+ avec un rayon propre plus large.",
      MilitaryCamp: "Production maximale de troupes, vitesse de conquête et frappes nucléaires (Atomique N6, Hydrogène N7, MIRV N8).",
      SAM: "Interception automatique des armes nucléaires entrantes.",
      MissileSilo: "Capacité de lancement atomique, hydrogène et MIRV.",
    },
    eras: ["Antique", "Classique", "Médiévale", "Renaissance", "Industrielle", "Atomique", "Moderne", "Futuriste"],
    stats: {
      reserve: "troupes max", troops: "troupes/s", gold: "or/s", radius: "rayon d’urbanisme", district_limit: "quartiers/type",
      reinforcements: "renforts", capture: "vitesse conquête", travel: "vitesse route",
      range: "portée", resistance: "résist. capture", defense: "réduct. pertes", fleet: "places flotte",
      docks: "navires simult.", repair: "réparation/s", speed: "vitesse navale", charges: "salves", fire_rate: "interceptions/min", build_time: "durée",
    },
    intro: "Fondez des Villes sur la carte et spécialisez leur rayon croissant avec 6 Quartiers reliés au réseau routier, ferroviaire et commercial.",
    note: "Les coûts, durées et rendements s’entendent pour un bâtiment à vitesse normale, avec total investi et gain net par palier.",
    level: "Niveau", era: "Ère", build: "Construire", upgrade: "Améliorer", invested: "investi", thisLevel: "ce niveau", sameGold: "Même budget", immediate: "Renforts directs",
    route: "Routes terrestres connectées dès N1", railway: "Voies ferrées au N6", nav: "Lignes de bâtiments",
    codex: makeCodex({
      eyebrow: "Codex stratégique", allLines: "Tout afficher", coreAnchor: "Noyau urbain", cityDistrict: "Quartier urbain", coastalOnly: "Côte uniquement",
      cartStopBonus: "Bonus d’arrêt chariot", foundationsHeading: "Fondations Villes & Quartiers", tilesUnit: "cases", secondsUnit: "s", perKindUnit: "/ type", samUnlock: "Antimissile SAM", districtCapUnlock: "{n}× Quartiers / type",
    }),
  },
  id: {
    roles: {
      City: "Kapasitas pasukan utama, radius bangun (+2 petak/lv), bala bantuan instan, dan batas level distrik.",
      Farm: "Populasi: produksi pasukan stabil dan kapasitas besar, seperempat kapasitas Kota setingkat.",
      Factory: "Emas tetap setiap detik, di mana saja: tanpa pantai atau rute. Pendapatan emas tetap tertinggi.",
      TradingPost: "Mengirim gerobak melalui jalur terhubung. Tiap pemberhentian membayar emas yang naik sesuai level dan panjang rute. Rel mulai N6.",
      Port: "Kapal perang, kapasitas armada, perbaikan, kecepatan maritim global, dan bonus gerobak tinggi.",
      Tower: "Pertahanan area dan ketahanan perebutan; mengaktifkan intersepsi anti-rudal SAM mulai N6+ dengan radius sendiri yang lebih luas.",
      MilitaryCamp: "Produksi pasukan puncak, kecepatan perebutan darat, dan peluncuran nuklir (Atom N6, Hidrogen N7, MIRV N8).",
      SAM: "Pencegatan otomatis senjata nuklir yang datang.",
      MissileSilo: "Kapasitas peluncuran atom, hidrogen, dan MIRV.",
    },
    eras: ["Kuno", "Klasik", "Abad Pertengahan", "Renaisans", "Industri", "Atom", "Modern", "Futuristik"],
    stats: {
      reserve: "maks. pasukan", troops: "pasukan/dtk", gold: "emas/dtk", radius: "radius bangun", district_limit: "distrik/jenis",
      reinforcements: "bala bantuan", capture: "cepat merebut", travel: "laju rute",
      range: "jarak jangkau", resistance: "tahan rebut", defense: "kurangi korban", fleet: "slot armada",
      docks: "perahu serentak", repair: "perbaikan/dtk", speed: "cepat laut", charges: "muatan", fire_rate: "intersep/mnt", build_time: "durasi",
    },
    intro: "Bangun Kota sebagai pusat wilayah dan lengkapi radiusnya dengan 6 Distrik yang terhubung ke jaringan jalan, rel, dan perdagangan.",
    note: "Nilai berlaku untuk satu bangunan pada kecepatan Normal beserta durasi, total biaya, dan tambahan tiap tingkat.",
    level: "Level", era: "Era", build: "Bangun", upgrade: "Upgrade", invested: "total", thisLevel: "level ini", sameGold: "Anggaran sama", immediate: "Pasukan instan",
    route: "Rute darat terhubung sejak N1", railway: "Rel kereta terbuka di N6", nav: "Jalur bangunan",
    codex: makeCodex({
      eyebrow: "Kodeks Strategi", allLines: "Semua Struktur", coreAnchor: "Jangkar Utama", cityDistrict: "Distrik Kota", coastalOnly: "Khusus Pesisir",
      cartStopBonus: "Bonus Pemberhentian", foundationsHeading: "Fondasi Kota & Distrik", tilesUnit: "petak", secondsUnit: "dtk", perKindUnit: "/ jenis", samUnlock: "Anti-Rudal SAM", districtCapUnlock: "{n}× Distrik / jenis",
    }),
  },
  it: {
    roles: {
      City: "Alloggiamento truppe principale, raggio di costruzione (+2 caselle/lv), rinforzi al potenziamento e limite livello dei distretti.",
      Farm: "Popolazione: produzione costante di truppe e grande capienza, un quarto di quella di una Città di pari livello.",
      Factory: "Oro costante ogni secondo, ovunque: senza costa né rotte. Il reddito d’oro costante più alto.",
      TradingPost: "Invia carri lungo rotte collegate. Ogni fermata paga oro che cresce con il livello e la lunghezza della rotta. Ferrovia da N6.",
      Port: "Navi da guerra, capacità flotta, riparazioni, velocità navale globale e alto bonus ai carri.",
      Tower: "Difesa d’area e resistenza alla conquista; attiva intercettazione antimissile SAM da N6+ con un raggio proprio più ampio.",
      MilitaryCamp: "Produzione truppe massima, velocità di conquista e lanci nucleari (Atomica N6, Idrogeno N7, MIRV N8).",
      SAM: "Intercettazione automatica delle armi nucleari in arrivo.",
      MissileSilo: "Capacità di lancio per armi atomiche, a idrogeno e MIRV.",
    },
    eras: ["Antica", "Classica", "Medievale", "Rinascimento", "Industriale", "Atomica", "Moderna", "Futurista"],
    stats: {
      reserve: "truppe max", troops: "truppe/s", gold: "oro/s", radius: "raggio urbano", district_limit: "distretti/tipo",
      reinforcements: "rinforzi", capture: "vel. conquista", travel: "vel. carri",
      range: "raggio difesa", resistance: "resist. conquista", defense: "riduz. perdite", fleet: "posti flotta",
      docks: "navi simult.", repair: "riparaz./s", speed: "vel. navale", charges: "salve", fire_rate: "intercetti/min", build_time: "durata",
    },
    intro: "Fonda Città sulla mappa per controllare il territorio e specializza il loro raggio con 6 Distretti collegati alla rete stradale e ferroviaria.",
    note: "I valori indicano costi e tempi per singolo edificio a velocità Normale, investimento totale e incremento per livello.",
    level: "Livello", era: "Era", build: "Costruisci", upgrade: "Migliora", invested: "investito", thisLevel: "questo livello", sameGold: "Stesso oro", immediate: "Truppe immediate",
    route: "Rotte terrestri connesse da N1", railway: "Ferrovie al livello N6", nav: "Linee di edifici",
    codex: makeCodex({
      eyebrow: "Codice Strategico", allLines: "Tutte le strutture", coreAnchor: "Nucleo centrale", cityDistrict: "Distretto urbano", coastalOnly: "Solo costa",
      cartStopBonus: "Bonus sosta carro", foundationsHeading: "Fondamenta Città e Distretti", tilesUnit: "caselle", secondsUnit: "s", perKindUnit: "/ tipo", samUnlock: "Antimissile SAM", districtCapUnlock: "{n}× Distretti / tipo",
    }),
  },
  ja: {
    roles: {
      City: "主力兵力収容、建設半径(+2マス/Lv)、強化時の即時増援、そして各地区の最大レベル上限を決定します。",
      Farm: "人口：安定した兵力生産と、同レベルの都市の4分の1にあたる大きな兵力上限。",
      Factory: "どこでも毎秒安定した金を生産。海岸も交易路も不要で、一定の金収入は最大です。",
      TradingPost: "つながった交易路に荷馬車を送ります。各停車地で、交易所のレベルと路線の長さに応じて増える金を支払います。Lv6以降は鉄道拠点。",
      Port: "軍艦建造、艦隊枠、修理、全海上ユニットの速度強化、そして高い荷馬車ボーナスを担います。",
      Tower: "範囲防御と占領耐性を提供し、Lv6以降は専用のより広い射程でSAM迎撃（核ミサイル防御）を自動展開します。",
      MilitaryCamp: "最大の兵力生産、制圧速度強化に加え、Lv6以降に核攻撃（原子N6・水爆N7・MIRV N8）を解放します。",
      SAM: "飛来する核兵器を自動迎撃。",
      MissileSilo: "原子・水素・MIRV兵器の発射能力。",
    },
    eras: ["古代", "古典", "中世", "ルネサンス", "産業", "原子力", "現代", "未来"],
    stats: {
      reserve: "最大兵力", troops: "兵/秒", gold: "金/秒", radius: "建設半径", district_limit: "地区上限/種",
      reinforcements: "即時増援", capture: "占領速度", travel: "輸送速度",
      range: "防衛射程", resistance: "占領耐性", defense: "損失軽減", fleet: "艦隊枠",
      docks: "同時出港", repair: "修理/秒", speed: "海上速度", charges: "弾数", fire_rate: "迎撃/分", build_time: "工期",
    },
    intro: "都市を建設して領土の核とし、拡大する都市圏内に道路・鉄道で繋がる6種類の地区を配置して経済と戦力を築きます。",
    note: "通常速度における建物1棟あたりの費用、工期、累計投資額、および各レベルでの純増分を表示しています。",
    level: "レベル", era: "時代", build: "建設", upgrade: "強化", invested: "累計", thisLevel: "増加分", sameGold: "同予算", immediate: "即時増援",
    route: "Lv1から道路網に接続", railway: "Lv6で鉄道を解放", nav: "建物ライン",
    codex: makeCodex({
      eyebrow: "戦略コーデックス", allLines: "すべて表示", coreAnchor: "中核都市", cityDistrict: "都市地区", coastalOnly: "沿岸専用",
      cartStopBonus: "荷馬車停車ボーナス", foundationsHeading: "都市と地区の基本ルール", tilesUnit: "マス", secondsUnit: "秒", perKindUnit: "/ 種", samUnlock: "SAM対ミサイル", districtCapUnlock: "{n}× 地区 / 種",
    }),
  },
  ko: {
    roles: {
      City: "핵심 병력 수용, 건설 반경(+2타일/Lv), 업그레이드 즉시 증원, 지구 최대 레벨 상한을 담당합니다.",
      Farm: "인구: 꾸준한 병력 생산과 같은 레벨 도시의 4분의 1에 해당하는 큰 병력 수용량.",
      Factory: "어디서든 매초 꾸준한 골드. 해안이나 교역로가 필요 없으며 고정 골드 수입이 가장 높습니다.",
      TradingPost: "연결된 교역로로 수레를 보냅니다. 정차할 때마다 교역소 레벨과 노선 길이에 따라 늘어나는 골드를 지급합니다. 6레벨부터 철도 허브.",
      Port: "전함 건조, 함대 슬롯, 수리, 전체 해상 속도 향상 및 높은 수레 정차 보너스를 제공합니다.",
      Tower: "범위 방어 및 점령 저항을 제공하며 6레벨부터 더 넓은 전용 반경의 SAM 미사일 방어 역할을 겸합니다.",
      MilitaryCamp: "최대 병력 생산, 점령 속도 보너스 및 6레벨부터 핵무기 발사(원자 N6·수소 N7·MIRV N8)를 해금합니다.",
      SAM: "날아오는 핵무기를 자동 요격.",
      MissileSilo: "원자·수소·MIRV 무기 발사 능력.",
    },
    eras: ["고대", "고전", "중세", "르네상스", "산업", "원자력", "현대", "미래"],
    stats: {
      reserve: "최대 병력", troops: "병력/초", gold: "골드/초", radius: "건설 반경", district_limit: "지구 한도/종",
      reinforcements: "즉시 증원", capture: "점령 속도", travel: "경로 속도",
      range: "방어 사거리", resistance: "점령 저항", defense: "피해 감소", fleet: "함대 슬롯",
      docks: "동시 출항", repair: "수리/초", speed: "해상 속도", charges: "장탄수", fire_rate: "요격/분", build_time: "시간",
    },
    intro: "지도에 도시를 세워 영토를 확보하고, 확장되는 반경 안에 도로와 철도로 연결된 6개 지구를 전략적으로 배치하세요.",
    note: "일반 속도 기준 건물 1개의 건설/업그레이드 비용, 소요 시간, 누적 투자액 및 레벨별 증가량을 표시합니다.",
    level: "레벨", era: "시대", build: "건설", upgrade: "업그레이드", invested: "누적", thisLevel: "이번 레벨", sameGold: "동일 예산", immediate: "즉시 증원",
    route: "1레벨부터 도로망 연결", railway: "6레벨 철도 해금", nav: "건물 계열",
    codex: makeCodex({
      eyebrow: "전략 코덱스", allLines: "전체 보기", coreAnchor: "핵심 도시", cityDistrict: "도시 지구", coastalOnly: "해안 전용",
      cartStopBonus: "수레 정차 보너스", foundationsHeading: "도시 및 지구 기본 규칙", tilesUnit: "타일", secondsUnit: "초", perKindUnit: "/ 종", samUnlock: "SAM 요격", districtCapUnlock: "{n}× 지구 / 종",
    }),
  },
  "pt-br": {
    roles: {
      City: "Alojamento principal de tropas, raio de construção (+2 casas/nv), reforços ao melhorar e limite de nível dos distritos.",
      Farm: "População: produção constante de tropas e grande capacidade, um quarto da de uma Cidade do mesmo nível.",
      Factory: "Ouro constante a cada segundo, em qualquer lugar: sem costa nem rotas. A maior renda de ouro constante.",
      TradingPost: "Envia carroças por rotas conectadas. Cada parada paga ouro que cresce com o nível e o comprimento da rota. Ferrovia a partir do N6.",
      Port: "Navios de guerra, capacidade de frota, reparo, velocidade marítima global e alto bônus para carroças.",
      Tower: "Defesa de área e resistência à conquista; ativa interceptação antimíssil SAM no N6+ com alcance próprio maior.",
      MilitaryCamp: "Produção máxima de tropas, velocidade de conquista e lançamentos nucleares (Atômica N6, Hidrogênio N7, MIRV N8).",
      SAM: "Interceptação automática de armas nucleares que chegam.",
      MissileSilo: "Capacidade para lançar armas atômicas, de hidrogênio e MIRV.",
    },
    eras: ["Antiga", "Clássica", "Medieval", "Renascimento", "Industrial", "Atômica", "Moderna", "Futurista"],
    stats: {
      reserve: "máx. tropas", troops: "tropas/s", gold: "ouro/s", radius: "raio urbano", district_limit: "distritos/tipo",
      reinforcements: "reforços", capture: "vel. conquista", travel: "vel. da rota",
      range: "alcance", resistance: "resist. conquista", defense: "redução de baixas", fleet: "vagas frota",
      docks: "barcos simult.", repair: "reparo/s", speed: "vel. marítima", charges: "salvas", fire_rate: "intercept./min", build_time: "tempo",
    },
    intro: "Funde Cidades no mapa e desenvolva seu raio crescente com 6 Distritos integrados à rede de estradas, trilhos e comércio.",
    note: "Valores por estrutura na velocidade Normal: custo, tempo de obra, total investido e ganho adicional de cada nível.",
    level: "Nível", era: "Era", build: "Construir", upgrade: "Melhorar", invested: "investido", thisLevel: "este nível", sameGold: "Mesmo ouro", immediate: "Reforço imediato",
    route: "Rotas terrestres conectadas no N1", railway: "Ferrovias no N6", nav: "Linhas de edifícios",
    codex: makeCodex({
      eyebrow: "Códice Estratégico", allLines: "Todos", coreAnchor: "Núcleo Central", cityDistrict: "Distrito Urbano", coastalOnly: "Somente Costa",
      cartStopBonus: "Bônus de Parada", foundationsHeading: "Fundamentos de Cidades e Distritos", tilesUnit: "casas", secondsUnit: "s", perKindUnit: "/ tipo", samUnlock: "SAM Antimíssil", districtCapUnlock: "{n}× Distritos / tipo",
    }),
  },
  ru: {
    roles: {
      City: "Основная вместимость войск, радиус застройки (+2 клетки/ур.), подкрепления при улучшении и потолок уровня районов.",
      Farm: "Население: стабильный прирост войск и большой лимит — четверть лимита города того же уровня.",
      Factory: "Стабильное золото каждую секунду где угодно: без побережья и маршрутов. Самый высокий постоянный доход.",
      TradingPost: "Отправляет повозки по связанным путям. Каждая остановка платит золото, растущее с уровнем поста и длиной маршрута. Ж/д узел с ур. 6.",
      Port: "Боевые корабли, слоты флота, ремонт, общая скорость флота и высокий бонус торговым повозкам.",
      Tower: "Оборона зоны и защита от захвата; с 6-го уровня активирует ПВО SAM с собственным, более широким радиусом.",
      MilitaryCamp: "Максимум производства войск, скорость захвата и ядерные удары (Атомная N6, Водородная N7, MIRV N8).",
      SAM: "Автоматический перехват входящего ядерного оружия.",
      MissileSilo: "Запуск атомных, водородных ракет и MIRV.",
    },
    eras: ["Древняя", "Классическая", "Средневековая", "Возрождение", "Индустриальная", "Атомная", "Новейшая", "Будущая"],
    stats: {
      reserve: "макс. войск", troops: "войск/с", gold: "золота/с", radius: "радиус города", district_limit: "районов/вид",
      reinforcements: "подкрепление", capture: "скор. захвата", travel: "скор. маршрута",
      range: "дальность", resistance: "сопротивл.", defense: "сниж. потерь", fleet: "слоты флота",
      docks: "судов разом", repair: "ремонт/с", speed: "мор. скорость", charges: "залпы", fire_rate: "перехв./мин", build_time: "время",
    },
    intro: "Основывайте Города для контроля карты и застраивайте их растущий радиус 6 районами, объединёнными в сеть дорог, ж/д и торговли.",
    note: "Показаны цены для одного здания при обычной скорости, время постройки, сумма вложений и чистый прирост каждого уровня.",
    level: "Уровень", era: "Эпоха", build: "Построить", upgrade: "Улучшить", invested: "всего", thisLevel: "этот ур.", sameGold: "Тот же бюджет", immediate: "Войска сразу",
    route: "Сухопутная сеть с 1-го ур.", railway: "Железные дороги на 6-м ур.", nav: "Линии зданий",
    codex: makeCodex({
      eyebrow: "Стратегический кодекс", allLines: "Все постройки", coreAnchor: "Центр города", cityDistrict: "Городской район", coastalOnly: "Только берег",
      cartStopBonus: "Бонус остановки", foundationsHeading: "Основы городов и районов", tilesUnit: "клеток", secondsUnit: "с", perKindUnit: "/ вид", samUnlock: "ПВО SAM", districtCapUnlock: "{n}× районов / вид",
    }),
  },
  tr: {
    roles: {
      City: "Ana asker kapasitesi, inşaat yarıçapı (+2 kare/sv.), yükseltme takviyesi ve bölge seviye sınırı.",
      Farm: "Nüfus: istikrarlı asker üretimi ve aynı seviyedeki bir Şehrin dörtte biri kadar büyük kapasite.",
      Factory: "Her yerde saniyede sabit altın: kıyı ya da rota gerekmez. En yüksek sabit altın geliri.",
      TradingPost: "Bağlı rotalara kervan gönderir. Her durak, karakol seviyesi ve rota uzunluğuyla artan altın öder. N6’dan itibaren demiryolu merkezi.",
      Port: "Savaş gemileri, filo yuvası, onarım, küresel deniz hızı ve yüksek kervan durağı bonusu.",
      Tower: "Alan savunması ve ele geçirilmeye direnç; N6+ seviyesinden itibaren kendi, daha geniş menziliyle SAM hava savunması sağlar.",
      MilitaryCamp: "En yüksek asker üretimi, fetih hızı ve N6+ nükleer fırlatma (Atom N6, Hidrojen N7, MIRV N8).",
      SAM: "Gelen nükleer silahları otomatik engeller.",
      MissileSilo: "Atom, hidrojen ve MIRV silahlarını fırlatma kapasitesi.",
    },
    eras: ["Antik", "Klasik", "Orta Çağ", "Rönesans", "Sanayi", "Atom", "Modern", "Fütüristik"],
    stats: {
      reserve: "maks. asker", troops: "asker/sn", gold: "altın/sn", radius: "şehir çapı", district_limit: "bölge/tür",
      reinforcements: "takviye", capture: "fetih hızı", travel: "rota hızı",
      range: "menzil", resistance: "ele geçir. direnci", defense: "kayıp azaltma", fleet: "filo yuvası",
      docks: "eşzamanlı gemi", repair: "onarım/sn", speed: "deniz hızı", charges: "salvo", fire_rate: "önleme/dk", build_time: "süre",
    },
    intro: "Haritada Şehirler kurun ve genişleyen menzillerini yollar, demiryolları ve ticarete bağlı 6 Bölge ile özelleştirin.",
    note: "Fiyatlar Normal hızda tek yapı içindir; yapım süresi, toplam yatırım ve her kademenin net artışını gösterir.",
    level: "Seviye", era: "Çağ", build: "İnşa Et", upgrade: "Yükselt", invested: "toplam", thisLevel: "bu seviye", sameGold: "Aynı bütçe", immediate: "Anında asker",
    route: "N1’den bağlı kara rotaları", railway: "N6’da demiryolu açılır", nav: "Bina hatları",
    codex: makeCodex({
      eyebrow: "Strateji Kodeksi", allLines: "Tüm Yapılar", coreAnchor: "Ana Merkez", cityDistrict: "Şehir Bölgesi", coastalOnly: "Sadece Kıyı",
      cartStopBonus: "Araba Durak Bonusu", foundationsHeading: "Şehir ve Bölge Temelleri", tilesUnit: "kare", secondsUnit: "sn", perKindUnit: "/ tür", samUnlock: "SAM Füze Kalkanı", districtCapUnlock: "{n}× Bölge / tür",
    }),
  },
  vi: {
    roles: {
      City: "Sức chứa quân chính, bán kính xây dựng (+2 ô/cấp), quân tiếp viện khi nâng cấp và trần cấp độ khu vực.",
      Farm: "Dân số: sản xuất quân đều đặn và sức chứa lớn, bằng một phần tư Thành phố cùng cấp.",
      Factory: "Vàng ổn định mỗi giây ở bất kỳ đâu: không cần bờ biển hay tuyến đường. Thu nhập vàng cố định cao nhất.",
      TradingPost: "Phái xe hàng theo các tuyến nối liền. Mỗi điểm dừng trả vàng tăng theo cấp trạm và độ dài tuyến. Đường sắt từ N6.",
      Port: "Tàu chiến, chỗ hạm đội, sửa chữa, tăng tốc hàng hải toàn quân và thưởng trạm xe hàng cao.",
      Tower: "Phòng thủ khu vực và kháng chiếm đóng; kích hoạt đánh chặn SAM từ N6+ với bán kính riêng rộng hơn.",
      MilitaryCamp: "Sản xuất quân tối đa, tốc độ chiếm đất và phóng hạt nhân (Nguyên tử N6, Hydro N7, MIRV N8).",
      SAM: "Tự động đánh chặn vũ khí hạt nhân đang tới.",
      MissileSilo: "Khả năng phóng vũ khí nguyên tử, hydro và MIRV.",
    },
    eras: ["Cổ đại", "Cổ điển", "Trung cổ", "Phục hưng", "Công nghiệp", "Nguyên tử", "Hiện đại", "Tương lai"],
    stats: {
      reserve: "quân tối đa", troops: "quân/giây", gold: "vàng/giây", radius: "bán kính xây", district_limit: "khu/loại",
      reinforcements: "tiếp viện", capture: "tốc độ chiếm", travel: "tốc độ tuyến",
      range: "tầm phòng thủ", resistance: "kháng chiếm", defense: "giảm tổn thất", fleet: "chỗ hạm đội",
      docks: "tàu cùng lúc", repair: "sửa/giây", speed: "tốc độ biển", charges: "loạt đạn", fire_rate: "chặn/phút", build_time: "thời gian",
    },
    intro: "Lập Thành phố trên bản đồ rồi phát triển 6 Khu vực trong bán kính mở rộng, liên kết chặt vào mạng lưới đường bộ, đường sắt và thương mại.",
    note: "Hiển thị chi phí, thời gian xây, tổng vốn đầu tư ở tốc độ Normal và phần cộng thêm ở mỗi cấp.",
    level: "Cấp", era: "Thời đại", build: "Xây", upgrade: "Nâng cấp", invested: "tổng", thisLevel: "cấp này", sameGold: "Cùng ngân sách", immediate: "Quân tức thì",
    route: "Kết nối đường bộ từ N1", railway: "Mở đường sắt ở N6", nav: "Dòng công trình",
    codex: makeCodex({
      eyebrow: "Cẩm nang chiến thuật", allLines: "Tất cả công trình", coreAnchor: "Đô thị trung tâm", cityDistrict: "Khu đô thị", coastalOnly: "Chỉ ven biển",
      cartStopBonus: "Thưởng điểm dừng", foundationsHeading: "Nền tảng Thành phố & Khu vực", tilesUnit: "ô", secondsUnit: "giây", perKindUnit: "/ loại", samUnlock: "Đánh chặn SAM", districtCapUnlock: "{n}× Khu vực / loại",
    }),
  },
  "zh-cn": {
    roles: {
      City: "核心兵力容量、建造半径（每级+2格）、升级即时增援以及所有城区的最高等级上限。",
      Farm: "人口：稳定造兵，并提供同级城市四分之一的兵力上限。",
      Factory: "随处每秒稳定产金，无需海岸或商路。固定金币收入最高。",
      TradingPost: "沿连通商路派出商车。每个停靠点支付的金币随贸易站等级与路线长度增长。6级起成为铁路枢纽。",
      Port: "建造战舰、增加船队与并发舰船上限、全军航海加速，并提供极高的商车停靠加成。",
      Tower: "区域防御与抗占领；从6级起以更大的专属半径兼作SAM防空反导。",
      MilitaryCamp: "峰值兵力产出与攻占速度加成，并从6级起解锁核打击（原子弹N6、氢弹N7、MIRV N8）。",
      SAM: "自动拦截来袭核武器。",
      MissileSilo: "发射原子弹、氢弹和MIRV的能力。",
    },
    eras: ["远古", "古典", "中世纪", "文艺复兴", "工业", "原子", "现代", "未来"],
    stats: {
      reserve: "最大兵力", troops: "兵力/秒", gold: "金币/秒", radius: "建造半径", district_limit: "城区上限/类",
      reinforcements: "即时增援", capture: "占领速度", travel: "路线速度",
      range: "防御射程", resistance: "抗占领权重", defense: "减损防御", fleet: "舰队位",
      docks: "并发船只", repair: "维修/秒", speed: "航海速度", charges: "弹药", fire_rate: "拦截/分钟", build_time: "工期",
    },
    intro: "在地图上建立城市核心，并在其不断扩大的半径内自由布局6大城区，接入道路、铁路与贸易网络。",
    note: "显示普通速度下单座建筑的建造与升级花费、工期、累计投入及每级净增益。",
    level: "等级", era: "时代", build: "建造", upgrade: "升级", invested: "累计", thisLevel: "本级", sameGold: "同预算", immediate: "即时增援",
    route: "1级即连通陆路", railway: "6级解锁铁路", nav: "建筑路线",
    codex: makeCodex({
      eyebrow: "战略图鉴", allLines: "全部建筑", coreAnchor: "核心锚点", cityDistrict: "城市城区", coastalOnly: "仅限沿海",
      cartStopBonus: "商车停靠加成", foundationsHeading: "城市与城区机制基础", tilesUnit: "格", secondsUnit: "秒", perKindUnit: "/ 类", samUnlock: "SAM反导", districtCapUnlock: "{n}× 城区 / 类",
    }),
  },
};

export const BUILDING_KINDS = Object.keys(lines);

function localeCode(locale: string): string {
  const normalized = locale.toLowerCase().replaceAll("_", "-");
  if (normalized === "pt" || normalized.startsWith("pt-")) return "pt-br";
  if (normalized === "tl" || normalized.startsWith("tl-")) return "fil";
  if (normalized === "zh" || normalized.startsWith("zh-")) return "zh-cn";
  return normalized.split("-")[0];
}

export function buildingLine(kind: string, locale: string) {
  const code = localeCode(locale);
  const names = localizedTiers[code]?.[kind as BuildingKind] ?? lines[kind]?.[code === "es" ? "es" : "en"];
  const localized = pageLocales[code] ?? pageLocales.en;
  return names?.map((name, index) => ({
    name,
    era: localized.eras[lines[kind].en.length === 4 ? Math.min(7, index + 5) : index],
  })) ?? [];
}

/** Localized name of era `index` (0 = Ancient … 7 = Futurist); one era per building level. */
export function eraName(index: number, locale: string): string {
  const code = localeCode(locale);
  return (pageLocales[code] ?? pageLocales.en).eras[index] ?? pageLocales.en.eras[index] ?? "";
}

export function buildingRole(kind: string, locale: string) {
  const code = localeCode(locale);
  return (pageLocales[code] ?? pageLocales.en).roles[kind as BuildingKind] ?? "";
}

const goldUnits: Record<string, string> = {
  ar: "ذهب", de: "Gold", en: "gold", es: "oro", fil: "ginto", fr: "or", id: "emas", it: "oro",
  ja: "ゴールド", ko: "골드", "pt-br": "ouro", ru: "золота", tr: "altın", vi: "vàng", "zh-cn": "金币",
};

const extraCodexLocales: Record<string, Partial<CodexCopy>> = {
  ar: {
    placementCity: "{citySpacing} خانات من مدنك",
    placementDistrict: "داخل المدينة · Nv ≤ المدينة · بلا حد لكل نوع",
    placementCoastal: "ساحلي داخل المدينة · Nv ≤ المدينة · بلا حد لكل نوع",
    sameGoldTooltip: "نفس ميزانية بناء {n} مبنى N1 جديد.",
    investedShort: "الإجمالي",
    maxLevel: "الحد N8",
    roleTagCoastal: "ساحلي",
    roleTagSam: "SAM N6+",
    roleTagNukes: "نووي N6–8",
    roleTagFactory: "ذهب ثابت",
    foundations: {
      cities: { title: "المدن ونطاق السيطرة", badge: "{baseRadius}–{maxRadius} خانة", body: "أسس المدن على أرضك على بُعد {citySpacing} خانات على الأقل من مدنك الأخرى. تضيف الترقية +{radiusStep} خانات للبناء وتعزيزات فورية. تبدأ المدن الجديدة بمستويين أقل من أعلى مدينة نشطة لديك، وبحد أدنى المستوى 1." },
      districts: { title: "المقاطعات والتجميع والاستيلاء", badge: "بلا حد لكل نوع", body: "ابنِ 6 مقاطعات بحرية داخل نطاق مدينتك: كل مبنى قريب ينضم إلى أقرب مدينة تغطيه، بلا حد لكل نوع، ومستوى المقاطعة ≤ المدينة. كل خانة تُحتل بشكل مستقل." },
      trade: { title: "شبكة القوافل والسكك الحديدية", badge: "مكافأة 25%–150%", body: "ترسل المراكز التجارية العربات عبر الطرق المتصلة. في رحلة الذهاب، يحصل مالك كل مبنى تتوقف عنده العربة على ذهب بحسب مكافأة التوقف. وعند عودتها، يحصل مركز الانطلاق على مكافأته." },
      evolutions: { title: "قفزات العصور والأسلحة الخارقة", badge: "فتح N6–N8", body: "8 عصور، عصر لكل مستوى: أول من يُكمل مبنى العصر يفتحه للجميع، ويختار كل لاعب بطاقة من 3. يمد المركز التجاري سككًا حديدية (N6)، وتفعل الأبراج دفاع SAM بمدى خاص أوسع من N6، وتفتح المعسكرات القنابل الذرية والهيدروجينية وMIRV من N6–N8." },
    },
  },
  de: {
    placementCity: "{citySpacing} Felder zu eigenen Städten",
    placementDistrict: "In Stadt · St. ≤ Stadt · kein Limit pro Typ",
    placementCoastal: "Küste in Stadt · St. ≤ Stadt · kein Limit pro Typ",
    sameGoldTooltip: "Entspricht den Baukosten von {n} neuen N1-Gebäuden.",
    investedShort: "Gesamt",
    maxLevel: "Max. N8",
    roleTagCoastal: "Küste",
    roleTagSam: "SAM N6+",
    roleTagNukes: "Nuklear N6–8",
    roleTagFactory: "Stetiges Gold",
    foundations: {
      cities: { title: "Städte & Bauradius", badge: "{baseRadius}–{maxRadius} Felder", body: "Gründe Städte auf eigenem Land mit mindestens {citySpacing} Feldern Abstand zu deinen anderen Städten. Jede Stufe gewährt +{radiusStep} Felder Bauradius, Truppenlimits und Sofortverstärkung. Neue Städte beginnen zwei Stufen unter deiner höchsten aktiven Stadt, mindestens auf Stufe 1." },
      districts: { title: "Bezirke, Zuordnung & Eroberung", badge: "Kein Limit pro Typ", body: "Errichte 6 Bezirke frei im Stadtradius: Jeder nahegelegene Bezirk gehört zur nächsten abdeckenden Stadt, ohne Limit pro Typ; Bezirk ≤ Stadtstufe gilt weiter. Eigene Felder werden separat erobert." },
      trade: { title: "Karawanen- & Schienennetz", badge: "25%–150% Stopp", body: "Handelsposten schicken Wagen über verbundene Routen. Auf der Hinfahrt erhält bei jedem Halt der Gebäudebesitzer Gold gemäß dem Stoppbonus. Bei der Rückkehr erhält der Handelsposten am Start seinen Bonus." },
      evolutions: { title: "Epochen-Upgrades & Superwaffen", badge: "N6–N8 Freischaltung", body: "8 Epochen, eine pro Stufe: Wer zuerst das Gebäude einer Epoche fertigstellt, öffnet sie für alle, und jeder wählt 1 von 3 Karten. Handelsposten bauen Eisenbahnen (N6); Türme aktivieren SAM-Abwehr ab N6 mit eigenem, größerem Radius; Militärlager schalten Atom (N6), Wasserstoff (N7) und MIRV (N8) frei." },
    },
  },
  fil: {
    placementCity: "{citySpacing} tile mula sa sariling Lungsod",
    placementDistrict: "Sa Lungsod · Ant. ≤ Lungsod · walang limitasyon bawat uri",
    placementCoastal: "Pampang sa Lungsod · Ant. ≤ Lungsod · walang limitasyon bawat uri",
    sameGoldTooltip: "Katumbas ng pagtatayo ng {n} bagong gusaling N1.",
    investedShort: "Kabuuan",
    maxLevel: "Max N8",
    roleTagCoastal: "Pampang",
    roleTagSam: "SAM N6+",
    roleTagNukes: "Nuklear N6–8",
    roleTagFactory: "Tuloy-tuloy na ginto",
    foundations: {
      cities: { title: "Mga Lungsod at Saklaw", badge: "{baseRadius}–{maxRadius} tile", body: "Magtayo sa sarili mong teritoryo nang hindi bababa sa {citySpacing} tile mula sa iba mo pang Lungsod. Bawat upgrade ay nagdadagdag ng +{radiusStep} tile, tropa, at agarang reinforcements. Ang bagong Lungsod ay nagsisimula nang dalawang antas sa ibaba ng pinakamataas mong aktibong Lungsod, sa antas 1 man lang." },
      districts: { title: "Mga Distrito at Pagpapangkat", badge: "Walang limitasyon bawat uri", body: "Malayang magtayo ng 6 Distrito sa sakop ng sariling Lungsod: bawat malapit na gusali ay sumasapi sa pinakamalapit na Lungsod na sumasakop dito, walang limitasyon bawat uri; Antas ng Distrito ≤ Lungsod pa rin." },
      trade: { title: "Konektadong Kalsada at Riles", badge: "25%–150% hinto", body: "Nagpapadala ng kariton ang mga sentro ng kalakalan sa magkakaugnay na ruta. Sa bawat hinto sa papuntang biyahe, tumatanggap ng ginto ang may-ari ng gusali ayon sa bonus nito. Tumatanggap naman ng bonus ang pinanggalingang gusali pagbalik ng kariton." },
      evolutions: { title: "Pagbabago ng Panahon", badge: "N6–N8 unlocks", body: "8 panahon, isa bawat antas: ang unang makatapos ng gusali ng panahon ang nagbubukas nito para sa lahat, at pipili ang bawat manlalaro ng 1 sa 3 card. Naglalatag ng Riles (N6) ang Trading Post; nagbubukas ng SAM anti-missile ang Tore sa N6+ na may sariling mas malawak na saklaw; nagbubukas ng Atom (N6), Hydrogen (N7), at MIRV (N8) ang Kampong Militar." },
    },
  },
  fr: {
    placementCity: "À {citySpacing} cases de vos Villes",
    placementDistrict: "En Ville · Nv ≤ Ville · sans limite par type",
    placementCoastal: "Côte en Ville · Nv ≤ Ville · sans limite par type",
    sameGoldTooltip: "Même budget que construire {n} nouvelles structures N1.",
    investedShort: "Total",
    maxLevel: "Max N8",
    roleTagCoastal: "Côtier",
    roleTagSam: "SAM N6+",
    roleTagNukes: "Nucléaire N6–8",
    roleTagFactory: "Or constant",
    foundations: {
      cities: { title: "Villes & rayon d’action", badge: "{baseRadius}–{maxRadius} cases", body: "Fondez des Villes sur vos terres à au moins {citySpacing} cases de vos autres Villes. Chaque niveau ajoute +{radiusStep} cases de rayon, capacité de troupes et renforts immédiats. Les nouvelles Villes commencent deux niveaux sous votre Ville active la plus avancée, au minimum au niveau 1." },
      districts: { title: "Quartiers, regroupement & conquête", badge: "Sans limite par type", body: "Construisez librement 6 Quartiers dans le rayon d’une Ville alliée : chaque bâtiment proche rejoint la Ville couvrante la plus proche, sans limite par type ; Niveau ≤ Ville s’applique toujours. Chaque case se capture indépendamment." },
      trade: { title: "Réseau connecté charrettes & rails", badge: "25%–150% arrêt", body: "Les comptoirs envoient des charrettes sur les routes connectées. À chaque arrêt à l’aller, le propriétaire du bâtiment reçoit de l’or selon son bonus d’arrêt. Le comptoir de départ touche son bonus au retour." },
      evolutions: { title: "Paliers d’ère & super-armes", badge: "Débloqués N6–N8", body: "8 ères, une par niveau : le premier à terminer le bâtiment d’une ère l’ouvre pour tous, et chacun choisit 1 carte sur 3. Le Comptoir pose le Rail (N6), la Tour active l’antimissile SAM dès N6 avec un rayon propre plus large, et le Camp Militaire débloque Atomique (N6), Hydrogène (N7) et MIRV (N8)." },
    },
  },
  id: {
    placementCity: "{citySpacing} petak dari Kota sendiri",
    placementDistrict: "Dalam Kota · Lv ≤ Kota · tanpa batas per jenis",
    placementCoastal: "Pesisir Kota · Lv ≤ Kota · tanpa batas per jenis",
    sameGoldTooltip: "Setara biaya membangun {n} struktur N1 baru.",
    investedShort: "Total",
    maxLevel: "Maks N8",
    roleTagCoastal: "Pesisir",
    roleTagSam: "SAM N6+",
    roleTagNukes: "Nuklir N6–8",
    roleTagFactory: "Emas tetap",
    foundations: {
      cities: { title: "Kota & Radius Wilayah", badge: "{baseRadius}–{maxRadius} petak", body: "Dirikan Kota di wilayah sendiri dengan jarak minimal {citySpacing} petak dari Kota lain milikmu. Tiap peningkatan menambah +{radiusStep} petak, batas pasukan, dan bantuan instan. Kota baru mulai dua tingkat di bawah Kota aktif tertinggi milikmu, minimal di tingkat 1." },
      districts: { title: "Distrik, Pengelompokan & Perebutan", badge: "Tanpa batas per jenis", body: "Bangun 6 Distrik bebas dalam radius Kota: setiap bangunan terdekat bergabung dengan Kota terdekat yang menaunginya, tanpa batas per jenis; Level Distrik ≤ Kota tetap berlaku. Setiap petak dapat direbut terpisah." },
      trade: { title: "Jaringan Gerobak & Rel", badge: "25%–150% henti", body: "Pos dagang mengirim gerobak melalui rute yang terhubung. Pada setiap pemberhentian dalam perjalanan pergi, pemilik bangunan menerima emas sesuai bonus pemberhentiannya. Pos asal menerima bonus saat gerobak kembali." },
      evolutions: { title: "Evolusi Era & Senjata Super", badge: "Buka di N6–N8", body: "8 era, satu per level: pemain pertama yang menyelesaikan bangunan sebuah era membukanya untuk semua, lalu tiap pemain memilih 1 dari 3 kartu. Pos Dagang membangun Rel (N6); Menara mengaktifkan anti-rudal SAM mulai N6 dengan radius sendiri yang lebih luas; Kamp Militer membuka Atom (N6), Hidrogen (N7), dan MIRV (N8)." },
    },
  },
  it: {
    placementCity: "A {citySpacing} caselle dalle tue Città",
    placementDistrict: "In Città · Lv ≤ Città · nessun limite per tipo",
    placementCoastal: "Costa in Città · Lv ≤ Città · nessun limite per tipo",
    sameGoldTooltip: "Pari al costo di costruzione di {n} nuove strutture N1.",
    investedShort: "Totale",
    maxLevel: "Max N8",
    roleTagCoastal: "Costiero",
    roleTagSam: "SAM N6+",
    roleTagNukes: "Nucleari N6–8",
    roleTagFactory: "Oro costante",
    foundations: {
      cities: { title: "Città e raggio di controllo", badge: "{baseRadius}–{maxRadius} caselle", body: "Fonda Città nel tuo territorio ad almeno {citySpacing} caselle dalle altre tue Città. Ogni potenziamento aggiunge +{radiusStep} caselle di raggio, capacità truppe e rinforzi immediati. Le nuove Città partono due livelli sotto la tua Città attiva di livello più alto, con un minimo di livello 1." },
      districts: { title: "Distretti, raggruppamento e conquista", badge: "Nessun limite per tipo", body: "Costruisci 6 Distretti liberamente nel raggio cittadino: ogni edificio vicino si unisce alla Città più vicina che lo copre, senza limiti per tipo; Livello Distretto ≤ Città resta valido. Caselle conquistabili separatamente." },
      trade: { title: "Rete commerciale e ferroviaria", badge: "25%–150% sosta", body: "Gli avamposti commerciali inviano carri lungo le rotte collegate. A ogni sosta all’andata, il proprietario dell’edificio riceve oro in base al bonus di sosta. L’avamposto di partenza riceve il suo bonus al ritorno." },
      evolutions: { title: "Svolte d’era e superarmi", badge: "Sblocchi N6–N8", body: "8 ere, una per livello: il primo a completare l’edificio di un’era la apre per tutti, e ogni giocatore sceglie 1 carta su 3. L’Avamposto posa le Ferrovie (N6); la Torre attiva la difesa SAM da N6 con un raggio proprio più ampio; il Campo Militare sblocca Atomica (N6), Idrogeno (N7) e MIRV (N8)." },
    },
  },
  ja: {
    placementCity: "自分の都市から{citySpacing}マス",
    placementDistrict: "都市圏内 · Lv≤都市 · 種類別上限なし",
    placementCoastal: "都市圏沿岸 · Lv≤都市 · 種類別上限なし",
    sameGoldTooltip: "新規N1施設を{n}棟建てるのと同等の予算です。",
    investedShort: "累計",
    maxLevel: "最大N8",
    roleTagCoastal: "沿岸",
    roleTagSam: "SAM N6+",
    roleTagNukes: "核 N6–8",
    roleTagFactory: "安定した金",
    foundations: {
      cities: { title: "都市と建設半径", badge: "{baseRadius}–{maxRadius} マス", body: "自分の領地で、ほかの自分の都市から{citySpacing}マス以上離して都市を設立します。強化ごとに半径+{radiusStep}マス、最大兵力、即時増援が増加します。新しい都市の初期レベルは、自分の稼働中の都市の最高レベルより2低くなります（最低レベル1）。" },
      districts: { title: "地区・所属と占領", badge: "種類別上限なし", body: "自都市の半径内に6種の地区を自由に建設できます。近くの建物は最も近いカバー都市に所属し、種類別の上限はありません（地区Lv ≤ 都市Lvは継続）。都市と地区は別マスで個別に占領可能です。" },
      trade: { title: "道路・鉄道の接続交易網", badge: "停車 25%–150%", body: "交易所はつながった交易路に荷馬車を送り出します。往路の停車ごとに、建物の所有者が停車ボーナスに応じた金を受け取ります。荷馬車が戻ると、出発した交易所にもボーナスが入ります。" },
      evolutions: { title: "時代進化と戦略兵器", badge: "N6–N8 解放", body: "レベルごとに1つ、全8時代。時代の建物を最初に完成させた者が全員にその時代を開き、各プレイヤーは3枚から1枚を選びます。交易所はN6で鉄道を敷き、防衛塔はN6から専用のより広い射程でSAM迎撃を兼ね、軍事キャンプはN6原子・N7水爆・N8 MIRVを解放します。" },
    },
  },
  ko: {
    placementCity: "내 도시에서 {citySpacing}타일",
    placementDistrict: "도시 내 · Lv≤도시 · 종류별 제한 없음",
    placementCoastal: "도시 해안 · Lv≤도시 · 종류별 제한 없음",
    sameGoldTooltip: "새 N1 건물 {n}개를 짓는 것과 같은 비용입니다.",
    investedShort: "누적",
    maxLevel: "최대 N8",
    roleTagCoastal: "해안",
    roleTagSam: "SAM N6+",
    roleTagNukes: "핵 N6–8",
    roleTagFactory: "꾸준한 골드",
    foundations: {
      cities: { title: "도시와 건설 반경", badge: "{baseRadius}–{maxRadius} 타일", body: "내 영토에서 다른 내 도시와 최소 {citySpacing}타일 떨어진 곳에 도시를 세우세요. 업그레이드마다 건설 반경 +{radiusStep}타일, 병력 수용량, 즉시 증원이 증가합니다. 새 도시는 내 활성 도시 중 최고 레벨보다 2레벨 낮게 시작하며, 최저 레벨은 1입니다." },
      districts: { title: "지구 소속 및 점령 규칙", badge: "종류별 제한 없음", body: "소유 도시 반경 안에 6개 지구를 자유롭게 배치하세요. 가까운 건물은 가장 가까운 커버 도시 소속이 되며 종류별 제한은 없습니다(지구 Lv ≤ 도시 Lv는 유지). 도시와 지구는 별도 타일이라 개별 점령됩니다." },
      trade: { title: "연결된 수레·철도 교역망", badge: "정차 25%–150%", body: "교역소는 연결된 교역로에 수레를 보냅니다. 가는 길에 정차할 때마다 해당 건물의 소유자가 정차 보너스에 따라 골드를 받습니다. 수레가 돌아오면 출발한 교역소가 보너스를 받습니다." },
      evolutions: { title: "시대 전환과 전략 병기", badge: "N6–N8 해금", body: "레벨마다 하나씩 8개 시대: 시대 건물을 가장 먼저 완성한 사람이 모두에게 시대를 열고, 각 플레이어는 카드 3장 중 1장을 고릅니다. 교역소는 N6에서 철도를 놓고, 방어탑은 N6부터 더 넓은 전용 반경으로 SAM 요격을 겸하며, 군사 캠프는 N6 원자·N7 수소·N8 MIRV를 해금합니다." },
    },
  },
  "pt-br": {
    placementCity: "A {citySpacing} casas das suas Cidades",
    placementDistrict: "Na Cidade · Nv ≤ Cidade · sem limite por tipo",
    placementCoastal: "Costa na Cidade · Nv ≤ Cidade · sem limite por tipo",
    sameGoldTooltip: "Equivale ao custo de construir {n} novas estruturas N1.",
    investedShort: "Total",
    maxLevel: "Máx N8",
    roleTagCoastal: "Costeiro",
    roleTagSam: "SAM N6+",
    roleTagNukes: "Nucleares N6–8",
    roleTagFactory: "Ouro constante",
    foundations: {
      cities: { title: "Cidades e raio urbano", badge: "{baseRadius}–{maxRadius} casas", body: "Funde Cidades em seu território a pelo menos {citySpacing} casas das suas outras Cidades. Cada melhoria adiciona +{radiusStep} casas ao raio, capacidade de tropas e reforços imediatos. Novas Cidades começam dois níveis abaixo da sua Cidade ativa de maior nível, com mínimo de nível 1." },
      districts: { title: "Distritos, agrupamento e captura", badge: "Sem limite por tipo", body: "Construa os 6 Distritos livremente dentro do raio urbano: cada edifício próximo se agrupa na Cidade mais próxima que o cobre, sem limite por tipo; Nível do Distrito ≤ Cidade continua valendo. Casas separadas são tomadas à parte." },
      trade: { title: "Rede de carroças e ferrovias", badge: "25%–150% parada", body: "Entrepostos enviam carroças por rotas conectadas. Em cada parada na ida, o dono do edifício recebe ouro de acordo com o bônus de parada. O entreposto de origem recebe seu bônus na volta." },
      evolutions: { title: "Saltos de era e superarmas", badge: "Desbloqueios N6–N8", body: "8 eras, uma por nível: o primeiro a concluir o edifício de uma era a abre para todos, e cada jogador escolhe 1 de 3 cartas. O Entreposto abre Ferrovia (N6); a Torre ativa interceptação SAM desde N6 com alcance próprio maior; o Acampamento libera Atômica (N6), Hidrogênio (N7) e MIRV (N8)." },
    },
  },
  ru: {
    placementCity: "{citySpacing} клетки от своих городов",
    placementDistrict: "В городе · Ур. ≤ Города · без лимита на вид",
    placementCoastal: "Берег города · Ур. ≤ Города · без лимита на вид",
    sameGoldTooltip: "Равно цене постройки {n} новых зданий 1-го уровня.",
    investedShort: "Всего",
    maxLevel: "Макс. N8",
    roleTagCoastal: "Берег",
    roleTagSam: "SAM N6+",
    roleTagNukes: "Ядерное N6–8",
    roleTagFactory: "Стабильное золото",
    foundations: {
      cities: { title: "Города и радиус застройки", badge: "{baseRadius}–{maxRadius} клеток", body: "Основывайте города на своей земле не ближе чем в {citySpacing} клетках от других своих городов. Улучшение даёт +{radiusStep} клетки радиуса, вместимость и мгновенные войска. Новые города начинают на два уровня ниже вашего активного города наивысшего уровня, но не ниже 1-го уровня." },
      districts: { title: "Районы, принадлежность и захват", badge: "Без лимита на вид", body: "6 районов свободно строятся в радиусе своего города: каждая близкая постройка принадлежит ближайшему покрывающему городу, без лимита на вид; ур. района ≤ ур. города сохраняется. Клетки захватываются отдельно." },
      trade: { title: "Сеть повозок и железных дорог", badge: "25%–150% бонус", body: "Торговые посты отправляют повозки по связанным маршрутам. На каждой остановке по пути к цели владелец здания получает золото по бонусу остановки. По возвращении бонус получает торговый пост, отправивший повозку." },
      evolutions: { title: "Эпохальные скачки и супероружие", badge: "Открытия N6–N8", body: "8 эпох, по одной на уровень: первый, кто достроит здание эпохи, открывает её для всех, и каждый выбирает 1 из 3 карт. Торговый пост прокладывает ж/д (N6), Башня с N6 получает перехват SAM с собственным, более широким радиусом, а Военный лагерь открывает Атомную (N6), Водородную (N7) и MIRV (N8)." },
    },
  },
  tr: {
    placementCity: "Kendi Şehirlerinden {citySpacing} kare",
    placementDistrict: "Şehir içi · Sv ≤ Şehir · tür sınırı yok",
    placementCoastal: "Şehir kıyısı · Sv ≤ Şehir · tür sınırı yok",
    sameGoldTooltip: "{n} yeni N1 bina inşa etme bütçesine eşittir.",
    investedShort: "Toplam",
    maxLevel: "Azami N8",
    roleTagCoastal: "Kıyı",
    roleTagSam: "SAM N6+",
    roleTagNukes: "Nükleer N6–8",
    roleTagFactory: "Sabit altın",
    foundations: {
      cities: { title: "Şehirler ve Kontrol Çapı", badge: "{baseRadius}–{maxRadius} kare", body: "Kendi toprağında, diğer Şehirlerinden en az {citySpacing} kare uzakta Şehir kur. Her seviye +{radiusStep} kare menzil, asker kapasitesi ve anında takviye kazandırır. Yeni Şehirler, en yüksek seviyeli faal Şehrinden iki seviye aşağıda başlar. En düşük başlangıç seviyesi 1'dir." },
      districts: { title: "Bölgeler, Gruplama ve Fetih", badge: "Tür başına sınır yok", body: "6 Bölge kendi Şehrinin çapında serbestçe kurulur: her yakın yapı, onu kapsayan en yakın Şehre katılır; tür başına sınır yok, Bölge Sv ≤ Şehir Sv sürer. Ayrı kareler bağımsız fethedilir." },
      trade: { title: "Bağlı Kervan ve Demiryolu Ağı", badge: "%25–%150 durak", body: "Ticaret noktaları bağlı güzergâhlara kervan gönderir. Gidiş yolundaki her durakta bina sahibi, durak bonusuna göre altın alır. Kervan dönünce çıkıştaki ticaret noktası da bonusunu alır." },
      evolutions: { title: "Çağ Atlamaları ve Süper Silahlar", badge: "N6–N8 açılışları", body: "Her seviyeye bir tane, 8 çağ: bir çağın binasını ilk bitiren onu herkese açar ve her oyuncu 3 karttan 1’ini seçer. Ticaret Karakolu N6’da Demiryolu döşer; Kule N6’dan itibaren kendi, daha geniş menziliyle SAM füze kalkanı kazanır; Askerî Kamp N6 Atom, N7 Hidrojen ve N8 MIRV açar." },
    },
  },
  vi: {
    placementCity: "Cách Thành phố của mình {citySpacing} ô",
    placementDistrict: "Trong Thành phố · Cấp ≤ TP · không giới hạn mỗi loại",
    placementCoastal: "Ven biển TP · Cấp ≤ TP · không giới hạn mỗi loại",
    sameGoldTooltip: "Tương đương ngân sách xây {n} công trình N1 mới.",
    investedShort: "Tổng",
    maxLevel: "Tối đa N8",
    roleTagCoastal: "Ven biển",
    roleTagSam: "SAM N6+",
    roleTagNukes: "Hạt nhân N6–8",
    roleTagFactory: "Vàng ổn định",
    foundations: {
      cities: { title: "Thành phố & Bán kính kiểm soát", badge: "{baseRadius}–{maxRadius} ô", body: "Lập Thành phố trên đất của bạn, cách các Thành phố khác của bạn ít nhất {citySpacing} ô. Mỗi cấp thêm +{radiusStep} ô bán kính, sức chứa quân và tiếp viện tức thì. Thành phố mới bắt đầu thấp hơn hai cấp so với Thành phố đang hoạt động cấp cao nhất của bạn, tối thiểu là cấp 1." },
      districts: { title: "Khu vực, Phân nhóm & Chiếm đóng", badge: "Không giới hạn mỗi loại", body: "Tự do đặt 6 Khu vực trong bán kính Thành phố: mỗi công trình gần thuộc về Thành phố gần nhất bao phủ nó, không giới hạn mỗi loại; Cấp Khu ≤ Thành phố vẫn áp dụng. Các ô được chiếm độc lập." },
      trade: { title: "Mạng xe hàng & đường sắt kết nối", badge: "Thưởng 25%–150%", body: "Thương điếm phái xe hàng theo các tuyến đường nối liền. Tại mỗi điểm dừng ở lượt đi, chủ công trình nhận vàng theo mức thưởng điểm dừng. Thương điếm xuất phát nhận thưởng khi xe hàng quay về." },
      evolutions: { title: "Bước ngoặt thời đại & Siêu vũ khí", badge: "Mở khóa N6–N8", body: "8 thời đại, mỗi cấp một: người đầu tiên hoàn thành công trình của thời đại sẽ mở nó cho mọi người, và mỗi người chọn 1 trong 3 thẻ. Trạm giao thương mở Đường sắt (N6); Tháp kích hoạt SAM đánh chặn từ N6 với bán kính riêng rộng hơn; Trại quân sự mở Nguyên tử (N6), Hydro (N7) và MIRV (N8)." },
    },
  },
  "zh-cn": {
    placementCity: "距己方城市 {citySpacing} 格",
    placementDistrict: "城市半径内 · 等级≤城市 · 每类无上限",
    placementCoastal: "城圈沿海 · 等级≤城市 · 每类无上限",
    sameGoldTooltip: "相当于建造 {n} 座全新 1 级建筑的预算。",
    investedShort: "总计",
    maxLevel: "满级 N8",
    roleTagCoastal: "沿海",
    roleTagSam: "SAM N6+",
    roleTagNukes: "核武 N6–8",
    roleTagFactory: "稳定金币",
    foundations: {
      cities: { title: "城市与建造半径", badge: "{baseRadius}–{maxRadius} 格", body: "在己方领土建立城市，须与己方其他城市至少相距 {citySpacing} 格。每次升级增加 +{radiusStep} 格半径、兵力上限与即时增援。新城市的初始等级比你已启用的最高等级城市低两级，最低为 1 级。" },
      districts: { title: "城区归属与独立占领", badge: "每类无上限", body: "6 大城区可自由建于己方城市半径内：每座邻近建筑归入覆盖它的最近城市，同类无上限；城区等级 ≤ 城市等级仍有效。城市与城区各自占格，互不绑定沦陷。" },
      trade: { title: "互联商路与铁路网络", badge: "25%–150% 停靠", body: "贸易站会沿连通的路线派出商车。去程每次停靠，都会按停靠加成向该建筑的所有者发放金币。商车返回时，始发贸易站获得自己的奖励。" },
      evolutions: { title: "时代蜕变与终极武库", badge: "N6–N8 解锁", body: "8 个时代，每级一个：第一个建成该时代建筑的玩家为所有人开启时代，每位玩家从 3 张卡中选 1 张。贸易站在 6 级开通铁路；防御塔自 6 级起以更大的专属半径兼任 SAM 防空反导；军事营地在 6/7/8 级解锁原子弹、氢弹与 MIRV。" },
    },
  },
};

export function buildingPageText(locale: string): PageLocale & { gold: string } {
  const code = localeCode(locale);
  const entry = pageLocales[code] ?? pageLocales.en;
  const extra = extraCodexLocales[code];
  return {
    ...entry,
    codex: extra ? { ...entry.codex, ...extra } : entry.codex,
    gold: goldUnits[code] ?? goldUnits.en,
  };
}
