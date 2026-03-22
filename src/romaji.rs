use std::collections::HashMap;

// ── 正解パターンツリー（Trie） ──────────────────────────────────────────────

/// 正解パターンを表現するトライノード。
/// ルートから葉まで辿ることで、すべての有効なローマ字入力パターンを表す。
#[derive(PartialEq, Clone)]
pub struct PatternNode {
    pub children: HashMap<char, PatternNode>,
    /// children の挿入順を保持する（variants_for_unit の順序に従うため）
    pub order: Vec<char>,
    /// このノードで入力が完了とみなせるか
    pub is_complete: bool,
    /// このノード時点のひらがな打鍵単位インデックス（表示用）
    pub unit_index: usize,
    /// このノードがどの variants の順序で最初に作られたか（小さいほど優先）
    pub priority: usize,
}

/// ひらがな打鍵単位リストから正解パターンツリーを構築する。
pub fn build_pattern_tree(units: &[String]) -> PatternNode {
    let mut root = PatternNode {
        children: HashMap::new(),
        is_complete: units.is_empty(),
        order: Vec::new(),
        unit_index: 0,
        priority: usize::MAX,
    };
    add_units_to_tree(&mut root, units, 0);
    root
}

/// ツリーを辿って入力を検証する。
///
/// 戻り値: `(is_valid_prefix, is_complete, current_unit_index)`
pub fn validate_input(tree: &PatternNode, typed: &str) -> (bool, bool, usize) {
    let mut current = tree;
    for c in typed.chars() {
        let c = c.to_ascii_lowercase();
        match current.children.get(&c) {
            Some(next) => current = next,
            None => return (false, false, tree.unit_index),
        }
    }
    (true, current.is_complete, current.unit_index)
}

/// 再帰的にツリーへ打鍵単位のバリアントを追加する。
fn add_units_to_tree(node: &mut PatternNode, units: &[String], unit_idx: usize) {
    if unit_idx >= units.len() {
        node.is_complete = true;
        return;
    }

    let (variants, next_unit_idx) = match units[unit_idx].as_str() {
        "ん" => (candidates_for_n(units, unit_idx), unit_idx + 1),
        "っ" if unit_idx + 1 < units.len() => (sokuon_variants(units, unit_idx), unit_idx + 2),
        _ => (variants_for_unit(&units[unit_idx]), unit_idx + 1),
    };

    for (v_idx, variant) in variants.iter().enumerate() {
        let chars: Vec<char> = variant.chars().collect();
        let leaf = insert_variant_chars(node, &chars, unit_idx, next_unit_idx, v_idx);
        add_units_to_tree(leaf, units, next_unit_idx);
    }
}

/// バリアント文字列をノードへ挿入し、末端ノードへの可変参照を返す。
/// 中間ノードには `unit_idx`、末端ノードには `next_unit_idx` を設定する。
fn insert_variant_chars<'a>(
    node: &'a mut PatternNode,
    chars: &[char],
    unit_idx: usize,
    next_unit_idx: usize,
    variant_order: usize,
) -> &'a mut PatternNode {
    let mut current = node;
    let last = chars.len().saturating_sub(1);
    for (i, &c) in chars.iter().enumerate() {
        let idx = if i == last { next_unit_idx } else { unit_idx };
        use std::collections::hash_map::Entry;
        match current.children.entry(c) {
            Entry::Vacant(e) => {
                let inserted = e.insert(PatternNode {
                    children: HashMap::new(),
                    order: Vec::new(),
                    is_complete: false,
                    unit_index: idx,
                    priority: variant_order,
                });
                current.order.push(c);
                current = inserted;
            }
            Entry::Occupied(o) => {
                current = o.into_mut();
                current.unit_index = current.unit_index.min(idx);
                current.priority = current.priority.min(variant_order);
            }
        }
    }
    current
}

// ── ひらがな分解 ────────────────────────────────────────────────────────────

/// ひらがな文字列を「打鍵単位」のリストへ分解する。
/// 小文字かな（ゃゅょ等）は直前の文字と結合する。
pub fn build_hiragana_units(s: &str) -> Vec<String> {
    const SMALL_KANA: &[char] = &[
        'ゃ', 'ゅ', 'ょ', 'ぁ', 'ぃ', 'ぅ', 'ぇ', 'ぉ', 'ゎ',
    ];

    let chars: Vec<char> = s.chars().collect();
    let mut units = Vec::new();
    let mut i = 0;

    while i < chars.len() {
        if i + 1 < chars.len() && SMALL_KANA.contains(&chars[i + 1]) {
            units.push(format!("{}{}", chars[i], chars[i + 1]));
            i += 2;
        } else {
            units.push(chars[i].to_string());
            i += 1;
        }
    }

    units
}

/// 打鍵単位に対して有効なローマ字バリアントの一覧を返す。
pub fn variants_for_unit(unit: &str) -> Vec<String> {
    let variants: &[&str] = match unit {
        // ── あ行 ─────────────────────────────────────────
        "あ" => &["a"],
        "い" => &["i"],
        "う" => &["u", "wu"],
        "うぃ" => &["wi", "whi", "uli", "uxi"],
        "うぇ" => &["we", "whe", "ule", "uxe"],
        "うぉ" => &["who", "ulo", "uxo"],
        "え" => &["e"],
        "お" => &["o"],

        // ── か行 ─────────────────────────────────────────
        "か" => &["ka", "ca"],
        "き" => &["ki"],
        "く" => &["ku", "cu", "qu"],
        "け" => &["ke"],
        "こ" => &["ko", "co"],
        "くぁ" => &["qa", "qwa", "kwa", "kula", "kuxa", "qula", "quwa", "cula", "cuxa"],
        "くぃ" => &["qi", "qwi", "kuli", "kuxi", "culi", "cuxi", "quli", "quxi"],
        "くぇ" => &["qe", "qwe", "kule", "kuxe", "cule", "cuxe", "qule", "quxe"],
        "くぉ" => &["qo", "qwo", "kulo", "kuxo", "culo", "cuxo", "qulo", "quxo"],
        "きゃ" => &["kya", "kilya", "kixya"],
        "きゅ" => &["kyu", "kilyu", "kixyu"],
        "きょ" => &["kyo", "kilyo", "kixyo"],

        // ── さ行 ─────────────────────────────────────────
        "さ" => &["sa"],
        "し" => &["si", "shi", "ci"],
        "す" => &["su"],
        "せ" => &["se", "ce"],
        "そ" => &["so"],
        "しゃ" => &["sya", "sha", "silya", "sixya", "cilya", "cixya"],
        "しゅ" => &["syu", "shu", "silyu", "sixyu", "cilyu", "cixyu"],
        "しぇ" => &["sye", "she", "sile", "sixe", "cile", "cixe"],
        "しょ" => &["syo", "sho", "silyo", "sixyo", "cilyo", "cixyo"],

        // ── た行 ─────────────────────────────────────────
        "た" => &["ta"],
        "ち" => &["ti", "chi"],
        "つ" => &["tu", "tsu"],
        "て" => &["te"],
        "てぃ" => &["thi", "teli", "texi"],
        "と" => &["to"],
        "ちゃ" => &["tya", "cha", "cya", "tilya", "tixya"],
        "ちゅ" => &["tyu", "chu", "cyu", "tilyu", "tixyu"],
        "ちぇ" => &["tye", "che", "cye", "tilye", "tixye"],
        "ちょ" => &["tyo", "cho", "cyo", "tilyo", "tixyo"],
        "とぅ" => &["twu", "tolu", "toxu"],

        // ── な行 ─────────────────────────────────────────
        "な" => &["na"],
        "に" => &["ni"],
        "ぬ" => &["nu"],
        "ね" => &["ne"],
        "の" => &["no"],
        "にゃ" => &["nya", "nilya", "nixya"],
        "にゅ" => &["nyu", "nilyu", "nixyu"],
        "にょ" => &["nyo", "nilyo", "nixyo"],

        // ── は行 ─────────────────────────────────────────
        "は" => &["ha"],
        "ひ" => &["hi"],
        "ふ" => &["fu", "hu"],
        "へ" => &["he"],
        "ほ" => &["ho"],
        "ひゃ" => &["hya", "hilya", "hixya"],
        "ひゅ" => &["hyu", "hilyu", "hixyu"],
        "ひょ" => &["hyo", "hilyo", "hixyo"],
        "ふぁ" => &["fa", "fula", "fuxa", "hula", "huxa"],
        "ふぃ" => &["fi", "fyi", "fuli", "fuxi", "huli", "huxi"],
        "ふぇ" => &["fe", "fule", "fuxe", "hule", "huxe"],
        "ふぉ" => &["fo", "fulo", "fuxo", "hulo", "huxo"],

        // ── ま行 ─────────────────────────────────────────
        "ま" => &["ma"],
        "み" => &["mi"],
        "む" => &["mu"],
        "め" => &["me"],
        "も" => &["mo"],
        "みゃ" => &["mya", "milya", "mixya"],
        "みゅ" => &["myu", "milyu", "mixyu"],
        "みょ" => &["myo", "milyo", "mixyo"],
        
        // ── や行 ─────────────────────────────────────────
        "や" => &["ya"],
        "ゆ" => &["yu"],
        "よ" => &["yo"],

        // ── ら行 ─────────────────────────────────────────
        "ら" => &["ra"],
        "り" => &["ri"],
        "る" => &["ru"],
        "れ" => &["re"],
        "ろ" => &["ro"],
        "りゃ" => &["rya", "rilya", "rixya"],
        "りゅ" => &["ryu", "rilyu", "rixyu"],
        "りょ" => &["ryo", "rilyo", "rixyo"],

        // ── わ行 ─────────────────────────────────────────
        "わ" => &["wa"],
        "を" => &["wo"],
        "ん" => &["n"],

        // ── ゔ行（濁音）──────────────────────────────────
        "ゔぁ" => &["va", "vula", "vuxa"],
        "ゔぃ" => &["vi", "vuli", "vuxi"],
        "ゔ" => &["vu"],
        "ゔぇ" => &["ve", "vule", "vuxe"],
        "ゔぉ" => &["vo", "vulo", "vuxo"],

        // ── が行（濁音）──────────────────────────────────
        "が" => &["ga"],
        "ぎ" => &["gi"],
        "ぐ" => &["gu"],
        "げ" => &["ge"],
        "ご" => &["go"],
        "ぎゃ" => &["gya", "gilya", "gixya"],
        "ぎゅ" => &["gyu", "gilyu", "gixyu"],
        "ぎょ" => &["gyo", "gilyo", "gixyo"],

        // ── ざ行（濁音）──────────────────────────────────
        "ざ" => &["za"],
        "じ" => &["ji", "zi"],
        "ず" => &["zu"],
        "ぜ" => &["ze"],
        "ぞ" => &["zo"],
        "じゃ" => &["ja", "jya", "zya", "jilya", "jixya", "zilya", "zixya"],
        "じゅ" => &["ju", "jyu", "zyu", "jilyu", "jixyu", "zilyu", "zixyu"],
        "じぇ" => &["je", "jye", "zye", "jilye", "jixye", "zilye", "zixye"],
        "じょ" => &["jo", "jyo", "zyo", "jilyo", "jixyo", "zilyo", "zixyo"],

        // ── だ行（濁音）──────────────────────────────────
        "だ" => &["da"],
        "ぢ" => &["di"],
        "づ" => &["du"],
        "で" => &["de"],
        "ど" => &["do"],
        "ぢゃ" => &["dya", "dilya", "dixya"],
        "ぢゅ" => &["dyu", "dilyu", "dixyu"],
        "ぢょ" => &["dyo", "dilyo", "dixyo"],
        "でぃ" => &["dhi", "deli", "dexi"],
        "でゅ" => &["dhu", "delyu", "dexyu"],

        // ── ば行（濁音）──────────────────────────────────
        "ば" => &["ba"],
        "び" => &["bi"],
        "ぶ" => &["bu"],
        "べ" => &["be"],
        "ぼ" => &["bo"],
        "びぃ" => &["byi", "bili", "bixi"],
        "びゃ" => &["bya", "bilya", "bixya"],
        "びゅ" => &["byu", "bilyu", "bixyu"],
        "びょ" => &["byo", "bilyo", "bixyo"],

        // ── ぱ行（半濁音）────────────────────────────────
        "ぱ" => &["pa"],
        "ぴ" => &["pi"],
        "ぷ" => &["pu"],
        "ぺ" => &["pe"],
        "ぽ" => &["po"],
        "ぴゃ" => &["pya", "pilya", "pixya"],
        "ぴゅ" => &["pyu", "pilyu", "pixyu"],
        "ぴょ" => &["pyo", "pilyo", "pixyo"],

        // ── 記号・長音符 ─────────────────────────────────
        "ー" | "-" => &["-"],

        _ => return vec![unit.to_ascii_lowercase()],
    };

    variants.iter().map(|s| s.to_ascii_lowercase()).collect()
}

// ── 内部ヘルパー ──────────────────────────────────────────────────────────────

/// 「ん」の入力候補を返す。
/// 後続単位が な行・にゃ行・や行 の場合は "nn" のみ、その他は "n" または "nn"。
fn candidates_for_n(units: &[String], n_idx: usize) -> Vec<String> {
    const RESTRICTED_FOLLOWERS: &[&str] = &[
        "あ", "い", "う", "え", "お",
        "な", "に", "ぬ", "ね", "の",
        "にゃ", "にゅ", "にょ",
        "や", "ゆ", "よ",
    ];
    let requires_double_n = match units.get(n_idx + 1) {
        Some(next) => RESTRICTED_FOLLOWERS.contains(&next.as_str()),
        // 最後の単位が「ん」の場合は nn のみを許可する
        None => true,
    };

    if requires_double_n {
        vec!["nn".to_string()]
    } else {
        vec!["n".to_string(), "nn".to_string()]
    }
}

/// 促音（っ）のバリアントを生成する。
/// 後続単位の各バリアントの先頭子音を重ねた文字列を返す。
fn sokuon_variants(units: &[String], sokuon_idx: usize) -> Vec<String> {
    variants_for_unit(&units[sokuon_idx + 1])
        .into_iter()
        .filter_map(|var| {
            let first_consonant = var
                .chars()
                .find(|&c| c.is_ascii_alphabetic() && !"aeiou".contains(c));
            first_consonant.map(|c| format!("{}{}", c, var))
        })
        .collect()
}

/// 指定ノードから「最初の候補」を辿ってローマ字文字列を構築する。
///
/// 各ステップで子ノードのうち `unit_index` が最小のものを選び、同値の場合は文字順で最小のキーを選ぶ。
fn build_first_candidate_from(node: &PatternNode) -> String {
    let mut cur = node;
    let mut out = String::new();
    // 防止ループ
    let mut steps = 0;
    while !cur.is_complete && !cur.children.is_empty() {
        // まず子の最小 priority を求める（variants の順序を尊重）
        let mut min_pri = usize::MAX;
        for v in cur.children.values() {
            if v.priority < min_pri {
                min_pri = v.priority;
            }
        }
        // priority が最小の子のうち、`order` に従って先頭のものを選ぶ
        let mut chosen_char: Option<char> = None;
        for &k in &cur.order {
            if let Some(v) = cur.children.get(&k) {
                if v.priority == min_pri {
                    chosen_char = Some(k);
                    break;
                }
            }
        }
        if let Some(k) = chosen_char {
            out.push(k);
            cur = cur.children.get(&k).unwrap();
        } else {
            break;
        }
        steps += 1;
        if steps > 1024 {
            break;
        }
    }
    out
}

/// ユーザが既に入力したローマ字 `typed` をそのまま先頭に表示し、
/// 残りはツリーから取得した最初の候補で補完した表示文字列を返す。
///
/// typed の一部がツリーとマッチする場合は、そのマッチしたノードから補完を開始する。
/// まったくマッチしない場合はルートから補完するが、入力済み部分は常にそのまま表示される。
pub fn candidate_display(tree: &PatternNode, typed: &str) -> String {
    let mut cur = tree;
    for c in typed.chars() {
        let lc = c.to_ascii_lowercase();
        match cur.children.get(&lc) {
            Some(next) => {
                cur = next;
            }
            None => break,
        }
    }

    // マッチしたノードから最初の候補を生成
    let suffix = build_first_candidate_from(cur);

    // 常に入力済み部分はそのまま表示し、後続を補完で埋める
    let mut result = String::new();
    result.push_str(typed);
    result.push_str(&suffix);
    result
}