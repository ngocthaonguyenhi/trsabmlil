//! Cantonese LSHK Jyutping (`粵拼`) `InputMethod` for Pluriaboard.
//!
//! Supports both toned (`nei5hou2`, `m4goi1`, `gwong2dung1waa2`) and toneless (`neihou`, `mgoi`,
//! `gwongdungwaa`) Jyutping input, greedy syllable segmentation with optional tone digits `1..=6`,
//! authentic Cantonese vernacular characters (`係`, `唔`, `冇`, `嘅`, `嗰`, `啲`, `咗`, `喺`, `畀`,
//! `佢`, `哋`, `嘢`, `睇`, `諗`), and partial multi-clause candidate selection.

use pluriaboard_keyboard_engine::{
    Candidate, CandidateKind, ImeCapabilities, ImeDecision, ImeViewContext, InputFieldType,
    InputMethod, InputMethodDescriptor, LogicalKey,
};
use pluriaboard_text_engine::Preedit;

/// Sorted `.rodata` multi-syllable Cantonese Jyutping phrase table (keyed by toneless joined Jyutping).
const PHRASE_LEXICON: &[(&str, &[&str])] = &[
    ("bindou", &["邊度"]),
    ("dimgaai", &["點解"]),
    ("dimjoeng", &["點樣"]),
    ("doze", &["多謝"]),
    ("gaajau", &["加油"]),
    ("gamjat", &["今日"]),
    ("gwongdung", &["廣東"]),
    ("gwongdungwaa", &["廣東話"]),
    ("gwongzau", &["廣州"]),
    ("haakhei", &["客氣"]),
    ("haujat", &["後日"]),
    ("hoenggong", &["香港"]),
    ("jamcaa", &["飲茶"]),
    ("jatjyu", &["日語"]),
    ("jaucin", &["有錢"]),
    ("jigin", &["意見"]),
    ("jinhau", &["然後"]),
    ("jyutjyu", &["粵語"]),
    ("jyutnaam", &["越南"]),
    ("jyutping", &["粵拼"]),
    ("keoidei", &["佢哋"]),
    ("matje", &["乜嘢"]),
    ("mgoi", &["唔該"]),
    ("mgoisaai", &["唔該晒"]),
    ("mhai", &["唔係"]),
    ("mhou", &["唔好"]),
    ("mouman", &["冇問題"]),
    ("moumantai", &["冇問題"]),
    ("mzi", &["唔知"]),
    ("neidei", &["你哋"]),
    ("neihou", &["你好"]),
    ("ngodei", &["我哋"]),
    ("oumun", &["澳門"]),
    ("pangjau", &["朋友"]),
    ("sikfaan", &["食飯"]),
    ("tingjat", &["聽日"]),
    ("zoigin", &["再見"]),
    ("zousan", &["早晨"]),
    ("zunggwok", &["中國"]),
    ("zungji", &["中意", "鍾意"]),
];

/// Sorted `.rodata` single-syllable Jyutping lexicon: `(toneless_syllable, &[(char, tone)])`.
const SYLLABLE_LEXICON: &[(&str, &[(&str, u8)])] = &[
    ("aa", &[("呀", 3), ("啊", 3), ("亞", 3)]),
    ("aai", &[("嗌", 3), ("捱", 4)]),
    ("aam", &[("啱", 1)]),
    ("aan", &[("晏", 3), ("眼", 5)]),
    ("ai", &[("矮", 2), ("挨", 1)]),
    ("ak", &[("握", 1), ("呃", 1)]),
    ("am", &[("暗", 3), ("啱", 1)]),
    ("au", &[("區", 1), ("嘔", 2)]),
    ("baa", &[("爸", 4), ("吧", 6), ("巴", 1)]),
    ("baak", &[("百", 3), ("白", 6), ("伯", 3)]),
    ("baan", &[("班", 1), ("板", 2), ("辦", 6)]),
    ("bei", &[("畀", 2), ("比", 2), ("被", 6)]),
    ("bin", &[("邊", 1), ("變", 3), ("便", 6)]),
    ("bo", &[("波", 1)]),
    ("bong", &[("幫", 1)]),
    ("bou", &[("報", 3), ("步", 6), ("部", 6)]),
    ("caa", &[("茶", 4), ("查", 4), ("差", 1)]),
    ("caang", &[("橙", 2), ("撐", 3)]),
    ("ce", &[("車", 1), ("且", 2)]),
    ("ceoi", &[("隨", 4), ("趣", 3), ("吹", 1)]),
    ("ceon", &[("春", 1), ("蠢", 2)]),
    ("ceot", &[("出", 1)]),
    ("ci", &[("次", 3), ("似", 5), ("詞", 4)]),
    ("cin", &[("錢", 4), ("前", 4), ("千", 1)]),
    ("cing", &[("請", 2), ("情", 4), ("清", 1)]),
    ("co", &[("錯", 3), ("初", 1), ("坐", 5)]),
    ("coi", &[("菜", 3), ("才", 4)]),
    ("cung", &[("重", 6), ("沖", 1)]),
    ("daa", &[("打", 2)]),
    ("daai", &[("大", 6), ("帶", 3)]),
    ("daan", &[("但", 6), ("單", 1), ("蛋", 2)]),
    ("dak", &[("得", 1), ("德", 1)]),
    ("dang", &[("等", 2), ("燈", 1)]),
    ("dei", &[("哋", 6), ("地", 6)]),
    ("di", &[("啲", 1)]),
    ("dim", &[("點", 2), ("店", 3)]),
    ("din", &[("電", 6), ("癲", 1)]),
    ("ding", &[("定", 6), ("頂", 2)]),
    ("do", &[("多", 1), ("朵", 2)]),
    ("dou", &[("都", 1), ("到", 3), ("度", 6), ("道", 6)]),
    ("duk", &[("讀", 6), ("毒", 6)]),
    ("dung", &[("東", 1), ("懂", 2), ("動", 6), ("冬", 1)]),
    ("faa", &[("花", 1), ("化", 3)]),
    ("faai", &[("快", 3), ("塊", 3)]),
    ("faan", &[("飯", 6), ("返", 1), ("反", 2), ("煩", 4)]),
    ("faat", &[("發", 3), ("法", 3)]),
    ("fan", &[("分", 1), ("瞓", 3), ("份", 6)]),
    ("fei", &[("飛", 1), ("非", 1), ("肥", 4)]),
    ("fo", &[("火", 2), ("科", 1), ("貨", 3)]),
    ("fong", &[("方", 1), ("放", 3), ("房", 4)]),
    ("fu", &[("夫", 1), ("苦", 2), ("富", 3)]),
    ("fung", &[("風", 1), ("封", 1)]),
    ("gaa", &[("家", 1), ("加", 1), ("價", 3)]),
    ("gaai", &[("解", 2), ("街", 1), ("界", 3)]),
    ("gam", &[("咁", 2), ("咁", 3), ("今", 1), ("金", 1)]),
    ("gan", &[("跟", 1), ("緊", 2)]),
    ("gau", &[("九", 2), ("夠", 3), ("舊", 6)]),
    ("ge", &[("嘅", 3)]),
    ("gei", &[("幾", 2), ("機", 1), ("記", 3)]),
    ("gin", &[("見", 3), ("件", 6)]),
    ("ging", &[("經", 1), ("驚", 1)]),
    ("go", &[("嗰", 2), ("個", 3), ("哥", 1), ("歌", 1)]),
    ("goi", &[("該", 1), ("改", 2)]),
    ("gong", &[("講", 2), ("港", 2), ("江", 1)]),
    ("gou", &[("高", 1), ("告", 3)]),
    ("gu", &[("古", 2), ("估", 2), ("故", 3)]),
    ("gui", &[("攰", 6)]),
    ("gung", &[("工", 1), ("公", 1), ("功", 1)]),
    ("gwaa", &[("瓜", 1), ("過", 3), ("掛", 3)]),
    ("gwai", &[("貴", 3), ("鬼", 2)]),
    ("gwo", &[("過", 3), ("果", 2)]),
    ("gwok", &[("國", 3), ("覺", 3)]),
    ("gwong", &[("廣", 2), ("光", 1)]),
    ("haa", &[("下", 6), ("哈", 1), ("蝦", 1)]),
    ("haak", &[("客", 3), ("黑", 1)]),
    ("haan", &[("閒", 4), ("限", 6)]),
    ("haang", &[("行", 4)]),
    ("hai", &[("係", 6), ("喺", 2), ("鞋", 4)]),
    ("ham", &[("喊", 3)]),
    ("hang", &[("肯", 2), ("幸", 6)]),
    ("hau", &[("後", 6), ("口", 2), ("候", 6)]),
    ("hei", &[("氣", 3), ("喜", 2), ("戲", 3)]),
    ("heoi", &[("去", 3), ("虛", 1)]),
    ("ho", &[("可", 2), ("河", 4)]),
    ("hoi", &[("開", 1), ("海", 2)]),
    ("hoeng", &[("香", 1), ("鄉", 1), ("向", 3)]),
    ("hok", &[("學", 6)]),
    ("hou", &[("好", 2), ("號", 6)]),
    ("jaa", &[("廿", 6), ("也", 5)]),
    ("jaak", &[("吃", 1)]),
    ("jam", &[("飲", 2), ("音", 1)]),
    ("jan", &[("人", 4), ("因", 1), ("恩", 1)]),
    ("jat", &[("一", 1), ("日", 6)]),
    ("jau", &[("有", 5), ("又", 6), ("由", 4), ("友", 5)]),
    ("je", &[("嘢", 5), ("夜", 6), ("爺", 4)]),
    ("ji", &[("意", 3), ("二", 6), ("易", 6)]),
    ("jin", &[("然", 4), ("煙", 1), ("現", 6)]),
    ("jing", &[("應", 1), ("英", 1), ("認", 6)]),
    ("jiu", &[("要", 3)]),
    ("joeng", &[("樣", 6), ("讓", 6), ("羊", 4)]),
    ("jung", &[("用", 6), ("容", 4)]),
    ("jyu", &[("語", 5), ("魚", 4), ("雨", 5), ("如", 4)]),
    ("jyun", &[("遠", 5), ("完", 4), ("願", 6), ("元", 4)]),
    ("jyut", &[("粵", 6), ("月", 6), ("越", 6)]),
    ("kaa", &[("卡", 1)]),
    ("kaau", &[("靠", 3), ("考", 2)]),
    ("kei", &[("企", 5), ("其", 4)]),
    ("keoi", &[("佢", 5)]),
    ("laa", &[("啦", 1)]),
    ("laai", &[("拉", 1), ("賴", 6)]),
    ("lai", &[("嚟", 4), ("禮", 5)]),
    ("lam", &[("林", 4)]),
    ("lau", &[("樓", 4), ("留", 4)]),
    ("lei", &[("嚟", 4), ("李", 5), ("理", 5)]),
    ("leng", &[("靚", 3), ("領", 5)]),
    ("lo", &[("囉", 1), ("攞", 2)]),
    ("loeng", &[("兩", 5), ("涼", 4), ("良", 4)]),
    ("lok", &[("落", 6), ("樂", 6)]),
    ("lou", &[("老", 5), ("路", 6)]),
    ("lung", &[("龍", 4)]),
    ("m", &[("唔", 4), ("五", 5)]),
    ("maa", &[("嗎", 3), ("媽", 1), ("馬", 5)]),
    ("maai", &[("買", 5), ("賣", 6)]),
    ("maan", &[("晚", 5), ("慢", 6), ("萬", 6)]),
    ("mai", &[("米", 5), ("咪", 1), ("咪", 6)]),
    ("man", &[("問", 6), ("文", 4), ("民", 4)]),
    ("mat", &[("乜", 1), ("物", 6)]),
    ("mei", &[("未", 6), ("美", 5), ("味", 6)]),
    ("min", &[("面", 6), ("免", 5)]),
    ("ming", &[("明", 4), ("名", 4)]),
    ("mou", &[("冇", 5), ("無", 4), ("母", 5)]),
    ("mun", &[("門", 4), ("滿", 5)]),
    ("naa", &[("拿", 4), ("那", 5)]),
    ("naam", &[("南", 4), ("男", 4)]),
    ("naan", &[("難", 4)]),
    ("nam", &[("諗", 2)]),
    ("nei", &[("你", 5), ("呢", 1)]),
    ("ng", &[("五", 5), ("吳", 4)]),
    ("ngaa", &[("牙", 4)]),
    ("ngaam", &[("啱", 1)]),
    ("ngaan", &[("眼", 5), ("顏", 4)]),
    ("ngo", &[("我", 5), ("餓", 6)]),
    ("ngoi", &[("愛", 3), ("外", 6)]),
    ("oi", &[("愛", 3)]),
    ("ok", &[("惡", 3)]),
    ("on", &[("安", 1), ("按", 3)]),
    ("ou", &[("澳", 3), ("奧", 3)]),
    ("paa", &[("怕", 3), ("爬", 4)]),
    ("paai", &[("派", 3), ("排", 4)]),
    ("pang", &[("朋", 4)]),
    ("pei", &[("皮", 4)]),
    ("ping", &[("拼", 3), ("平", 4)]),
    ("po", &[("婆", 4), ("破", 3)]),
    ("saai", &[("晒", 3), ("嘥", 1)]),
    ("saam", &[("三", 1), ("衫", 1)]),
    ("saan", &[("山", 1), ("散", 3)]),
    ("sai", &[("西", 1), ("細", 3), ("洗", 2)]),
    ("sam", &[("心", 1), ("深", 1)]),
    ("san", &[("新", 1), ("晨", 4), ("身", 1)]),
    ("sap", &[("十", 6), ("濕", 1)]),
    ("se", &[("寫", 2), ("社", 5), ("些", 1)]),
    ("sei", &[("四", 3), ("死", 2)]),
    ("seoi", &[("水", 2), ("歲", 3), ("誰", 4)]),
    ("seon", &[("信", 3), ("順", 6)]),
    ("si", &[("是", 6), ("事", 6), ("時", 4), ("試", 3), ("詩", 1)]),
    ("sik", &[("食", 6), ("識", 1), ("色", 1)]),
    ("sin", &[("先", 1), ("線", 3)]),
    ("sing", &[("星", 1), ("城", 4), ("聲", 1)]),
    ("siu", &[("少", 2), ("小", 2), ("笑", 3)]),
    ("so", &[("傻", 4), ("所", 2)]),
    ("soeng", &[("想", 2), ("上", 6), ("常", 4)]),
    ("syu", &[("書", 1), ("樹", 6)]),
    ("syun", &[("算", 3), ("選", 2), ("船", 4)]),
    ("taa", &[("他", 1), ("她", 1)]),
    ("taai", &[("太", 3), ("態", 3)]),
    ("tai", &[("睇", 2), ("題", 4), ("體", 2)]),
    ("tim", &[("添", 1), ("甜", 4)]),
    ("tin", &[("天", 1), ("田", 4)]),
    ("ting", &[("聽", 1), ("停", 4)]),
    ("to", &[("拖", 1)]),
    ("toi", &[("台", 4), ("檯", 2)]),
    ("tung", &[("同", 4), ("通", 1), ("痛", 3)]),
    ("waa", &[("話", 6), ("話", 2), ("華", 4), ("畫", 2)]),
    ("waai", &[("壞", 6)]),
    ("waan", &[("玩", 2), ("還", 4), ("灣", 1)]),
    ("wai", &[("為", 4), ("位", 6)]),
    ("wan", &[("搵", 2), ("雲", 4), ("運", 6)]),
    ("wing", &[("永", 5), ("榮", 4)]),
    ("wo", &[("和", 4), ("喎", 3)]),
    ("wong", &[("黃", 4), ("王", 4)]),
    ("wu", &[("湖", 4), ("護", 6)]),
    ("wui", &[("會", 5), ("回", 4)]),
    ("zaa", &[("揸", 1), ("詐", 3)]),
    ("zaai", &[("齋", 1)]),
    ("zaam", &[("站", 6), ("暫", 6)]),
    ("zaan", &[("讚", 3), ("賺", 6)]),
    ("zai", &[("仔", 2), ("制", 3)]),
    ("zam", &[("斟", 1)]),
    ("zan", &[("真", 1)]),
    ("zat", &[("質", 1)]),
    ("zau", &[("就", 6), ("走", 2), ("州", 1), ("酒", 2)]),
    ("ze", &[("謝", 6), ("姐", 2), ("借", 3)]),
    ("zek", &[("隻", 3)]),
    ("zi", &[("知", 1), ("字", 6), ("子", 2), ("自", 6)]),
    ("zik", &[("即", 1), ("直", 6)]),
    ("zing", &[("正", 3), ("整", 2), ("靜", 6)]),
    ("ziu", &[("朝", 1), ("照", 3)]),
    ("zo", &[("咗", 2), ("左", 2), ("助", 6)]),
    ("zoi", &[("再", 3), ("在", 6)]),
    ("zok", &[("作", 3)]),
    ("zou", &[("早", 2), ("做", 6), ("組", 2)]),
    ("zung", &[("中", 1), ("仲", 6), ("鐘", 1), ("種", 2)]),
    ("zyu", &[("住", 6), ("主", 2), ("豬", 1)]),
    ("zyun", &[("轉", 2), ("專", 1)]),
];

#[derive(Debug, Clone)]
struct JyutpingSpan {
    base: String,
    tone: Option<u8>,
    raw_end: usize,
}

#[derive(Debug, Clone)]
struct RankedJyutping {
    candidate: Candidate,
    consumed_raw_bytes: usize,
}

fn segment_jyutping(raw: &str) -> Vec<JyutpingSpan> {
    let bytes = raw.as_bytes();
    let mut spans = Vec::new();
    let mut pos = 0;

    while pos < bytes.len() {
        if bytes[pos] == b'\'' {
            pos += 1;
            continue;
        }

        // Scan up to 6 alphabetic letters for longest valid Jyutping base syllable.
        let mut alpha_end = pos;
        while alpha_end < bytes.len()
            && alpha_end - pos < 6
            && bytes[alpha_end].is_ascii_alphabetic()
        {
            alpha_end += 1;
        }

        let mut matched: Option<(usize, &str)> = None;
        for end in (pos + 1..=alpha_end).rev() {
            let slice = &raw[pos..end];
            if SYLLABLE_LEXICON
                .binary_search_by_key(&slice, |&(syl, _)| syl)
                .is_ok()
            {
                matched = Some((end, slice));
                break;
            }
        }

        if let Some((end, base)) = matched {
            let mut raw_end = end;
            let tone = if raw_end < bytes.len() && (b'1'..=b'6').contains(&bytes[raw_end]) {
                let t = bytes[raw_end] - b'0';
                raw_end += 1;
                Some(t)
            } else {
                None
            };
            if raw_end < bytes.len() && bytes[raw_end] == b'\'' {
                raw_end += 1;
            }
            spans.push(JyutpingSpan {
                base: base.to_owned(),
                tone,
                raw_end,
            });
            pos = raw_end;
        } else {
            let next_pos = pos + 1;
            spans.push(JyutpingSpan {
                base: raw[pos..next_pos].to_owned(),
                tone: None,
                raw_end: next_pos,
            });
            pos = next_pos;
        }
    }

    spans
}

impl JyutpingSpan {
    fn display(&self) -> String {
        match self.tone {
            Some(t) => format!("{}{t}", self.base),
            None => self.base.clone(),
        }
    }
}

/// Cantonese LSHK Jyutping `InputMethod`.
#[derive(Debug, Clone)]
pub struct JyutpingInputMethod {
    descriptor: InputMethodDescriptor,
    raw_input: String,
    cached_preedit: Option<Preedit>,
    ranked: Vec<RankedJyutping>,
}

impl Default for JyutpingInputMethod {
    fn default() -> Self {
        Self::new()
    }
}

impl JyutpingInputMethod {
    pub fn new() -> Self {
        Self {
            descriptor: InputMethodDescriptor {
                id: "yue.jyutping".to_owned(),
                language_tag: "yue-Hant".to_owned(),
                display_name: "粵語 (粵拼)".to_owned(),
                capabilities: ImeCapabilities {
                    uses_composition: true,
                    provides_candidates: true,
                    supports_word_recomposition: false,
                },
            },
            raw_input: String::new(),
            cached_preedit: None,
            ranked: Vec::new(),
        }
    }

    fn should_bypass_field(field_type: InputFieldType) -> bool {
        matches!(
            field_type,
            InputFieldType::Email
                | InputFieldType::Uri
                | InputFieldType::Number
                | InputFieldType::Phone
                | InputFieldType::Password
        )
    }

    fn rebuild_state(&mut self) -> (Preedit, Vec<Candidate>) {
        let spans = segment_jyutping(&self.raw_input);
        let preedit_text = spans
            .iter()
            .map(JyutpingSpan::display)
            .collect::<Vec<_>>()
            .join(" ");
        let preedit = Preedit::at_end(preedit_text);

        let mut ranked = Vec::new();

        // 1. Multi-syllable Cantonese phrase matches.
        for count in (2..=spans.len()).rev() {
            let joined: String = spans[..count].iter().map(|s| s.base.as_str()).collect();
            let consumed = spans[count - 1].raw_end;
            let annot = spans[..count]
                .iter()
                .map(JyutpingSpan::display)
                .collect::<Vec<_>>()
                .join(" ");

            if let Ok(idx) = PHRASE_LEXICON.binary_search_by_key(&joined.as_str(), |&(k, _)| k) {
                for &phrase in PHRASE_LEXICON[idx].1 {
                    ranked.push(RankedJyutping {
                        candidate: Candidate {
                            text: phrase.to_owned(),
                            annotation: Some(annot.clone()),
                            kind: CandidateKind::Conversion,
                        },
                        consumed_raw_bytes: consumed,
                    });
                }
            }
        }

        // 2. Single-syllable matches, prioritizing explicit tone `1..=6` when typed.
        if let Some(first) = spans.first() {
            if let Ok(idx) =
                SYLLABLE_LEXICON.binary_search_by_key(&first.base.as_str(), |&(k, _)| k)
            {
                let entries = SYLLABLE_LEXICON[idx].1;
                if let Some(wanted_tone) = first.tone {
                    for &(ch, t) in entries {
                        if t == wanted_tone {
                            ranked.push(RankedJyutping {
                                candidate: Candidate {
                                    text: ch.to_owned(),
                                    annotation: Some(format!("{}{t}", first.base)),
                                    kind: CandidateKind::Conversion,
                                },
                                consumed_raw_bytes: first.raw_end,
                            });
                        }
                    }
                } else {
                    for &(ch, t) in entries {
                        if !ranked.iter().any(|r| r.candidate.text == ch) {
                            ranked.push(RankedJyutping {
                                candidate: Candidate {
                                    text: ch.to_owned(),
                                    annotation: Some(format!("{}{t}", first.base)),
                                    kind: CandidateKind::Conversion,
                                },
                                consumed_raw_bytes: first.raw_end,
                            });
                        }
                    }
                }
            }
        }

        if !self.raw_input.is_empty() {
            ranked.push(RankedJyutping {
                candidate: Candidate {
                    text: self.raw_input.clone(),
                    annotation: None,
                    kind: CandidateKind::Conversion,
                },
                consumed_raw_bytes: self.raw_input.len(),
            });
        }

        let candidates = ranked.iter().map(|r| r.candidate.clone()).collect();
        self.cached_preedit = Some(preedit.clone());
        self.ranked = ranked;
        (preedit, candidates)
    }

    fn apply_selection(&mut self, index: usize) -> Option<ImeDecision> {
        let selected = self.ranked.get(index)?.clone();
        let consumed = selected.consumed_raw_bytes.min(self.raw_input.len());
        self.raw_input.drain(..consumed);

        if self.raw_input.is_empty() {
            self.reset();
            Some(ImeDecision::Commit {
                text: selected.candidate.text,
                remaining_preedit: None,
                candidates: Vec::new(),
                passthrough_trigger: false,
            })
        } else {
            let (next_preedit, next_candidates) = self.rebuild_state();
            Some(ImeDecision::Commit {
                text: selected.candidate.text,
                remaining_preedit: Some(next_preedit),
                candidates: next_candidates,
                passthrough_trigger: false,
            })
        }
    }

    fn handle_char_input(&mut self, ch: char) -> ImeDecision {
        // Digits `1..=6` immediately after letters act as Jyutping tone numbers!
        let last_is_alpha = self
            .raw_input
            .bytes()
            .last()
            .is_some_and(|b| b.is_ascii_alphabetic());

        if ch.is_ascii_alphabetic()
            || (ch == '\'' && self.is_composing())
            || (('1'..='6').contains(&ch) && last_is_alpha)
        {
            self.raw_input.push(ch.to_ascii_lowercase());
            let (preedit, candidates) = self.rebuild_state();
            return ImeDecision::UpdatePreedit {
                preedit,
                candidates,
            };
        }

        if let Some(fw) = match ch {
            ',' => Some("，"),
            '.' => Some("。"),
            '?' => Some("？"),
            '!' => Some("！"),
            _ => None,
        } {
            let prefix = self.flush_composition().unwrap_or_default();
            return ImeDecision::Commit {
                text: format!("{prefix}{fw}"),
                remaining_preedit: None,
                candidates: Vec::new(),
                passthrough_trigger: false,
            };
        }

        if let Some(committed) = self.flush_composition() {
            ImeDecision::Commit {
                text: committed,
                remaining_preedit: None,
                candidates: Vec::new(),
                passthrough_trigger: true,
            }
        } else {
            ImeDecision::PassThrough
        }
    }
}

impl InputMethod for JyutpingInputMethod {
    fn descriptor(&self) -> &InputMethodDescriptor {
        &self.descriptor
    }

    fn is_composing(&self) -> bool {
        !self.raw_input.is_empty()
    }

    fn current_preedit(&self) -> Option<&Preedit> {
        self.cached_preedit.as_ref()
    }

    fn process_key(&mut self, key: &LogicalKey, ctx: &ImeViewContext<'_>) -> ImeDecision {
        if Self::should_bypass_field(ctx.field_type) {
            return ImeDecision::PassThrough;
        }

        match key {
            LogicalKey::Char(ch) => self.handle_char_input(*ch),
            LogicalKey::Backspace => {
                if self.raw_input.pop().is_none() {
                    return ImeDecision::PassThrough;
                }
                if self.raw_input.is_empty() {
                    self.reset();
                    ImeDecision::CancelPreedit
                } else {
                    let (preedit, candidates) = self.rebuild_state();
                    ImeDecision::UpdatePreedit {
                        preedit,
                        candidates,
                    }
                }
            }
            LogicalKey::Space => {
                if self.is_composing() {
                    self.apply_selection(0)
                        .unwrap_or(ImeDecision::CancelPreedit)
                } else {
                    ImeDecision::PassThrough
                }
            }
            LogicalKey::Enter => {
                if self.is_composing() {
                    let raw = std::mem::take(&mut self.raw_input);
                    self.reset();
                    ImeDecision::Commit {
                        text: raw,
                        remaining_preedit: None,
                        candidates: Vec::new(),
                        passthrough_trigger: false,
                    }
                } else {
                    ImeDecision::PassThrough
                }
            }
            LogicalKey::Escape => {
                if self.is_composing() {
                    self.reset();
                    ImeDecision::CancelPreedit
                } else {
                    ImeDecision::PassThrough
                }
            }
            LogicalKey::Tab | LogicalKey::Text(_) => {
                if let Some(committed) = self.flush_composition() {
                    ImeDecision::Commit {
                        text: committed,
                        remaining_preedit: None,
                        candidates: Vec::new(),
                        passthrough_trigger: true,
                    }
                } else {
                    ImeDecision::PassThrough
                }
            }
        }
    }

    fn select_candidate(&mut self, index: usize, _ctx: &ImeViewContext<'_>) -> ImeDecision {
        self.apply_selection(index)
            .unwrap_or(ImeDecision::ConsumedNoChange { candidates: None })
    }

    fn flush_composition(&mut self) -> Option<String> {
        if !self.is_composing() {
            return None;
        }
        let top = self
            .ranked
            .first()
            .map_or_else(|| self.raw_input.clone(), |r| r.candidate.text.clone());
        self.reset();
        Some(top)
    }

    fn reset(&mut self) {
        self.raw_input.clear();
        self.cached_preedit = None;
        self.ranked.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pluriaboard_keyboard_engine::{
        AutoCapMode, InputContext, KeyAction, KeyEvent, KeyboardEngine, KeyboardLayout,
        PluriaboardEngine,
    };
    use pluriaboard_text_engine::{GraphemeTextBuffer, HostCapabilities, SurroundingSnapshot};

    #[test]
    fn jyutping_lexicons_are_strictly_sorted() {
        for pair in PHRASE_LEXICON.windows(2) {
            assert!(
                pair[0].0 < pair[1].0,
                "Cantonese PHRASE_LEXICON out of order: '{}' >= '{}'",
                pair[0].0,
                pair[1].0
            );
        }
        for pair in SYLLABLE_LEXICON.windows(2) {
            assert!(
                pair[0].0 < pair[1].0,
                "Cantonese SYLLABLE_LEXICON out of order: '{}' >= '{}'",
                pair[0].0,
                pair[1].0
            );
        }
    }

    #[test]
    fn jyutping_handles_toned_and_toneless_cantonese_vernacular() {
        let mut engine = PluriaboardEngine::with_components(
            Box::new(GraphemeTextBuffer::default()),
            Box::new(JyutpingInputMethod::new()),
            KeyboardLayout::qwerty_en(),
        );
        engine.on_focus_in(
            InputContext {
                auto_capitalize: AutoCapMode::None,
                host_caps: HostCapabilities::android(),
                ..InputContext::default()
            },
            SurroundingSnapshot::default(),
        );

        // Toned Jyutping: "m4goi1" -> preedit "m4 goi1", commits "唔該"
        for ch in "m4goi1".chars() {
            engine.handle_key(KeyEvent::KeyPress {
                action: KeyAction::Character(ch),
                is_repeat: false,
            });
        }
        assert_eq!(
            engine.buffer().preedit().map(|p| p.text.as_str()),
            Some("m4 goi1")
        );
        engine.handle_key(KeyEvent::KeyPress {
            action: KeyAction::Space,
            is_repeat: false,
        });
        assert_eq!(engine.buffer().text_before_cursor(), "唔該");

        // Explicit tone disambiguation: `hai2` -> `喺` vs `hai6` -> `係`
        for ch in "hai2".chars() {
            engine.handle_key(KeyEvent::KeyPress {
                action: KeyAction::Character(ch),
                is_repeat: false,
            });
        }
        engine.handle_key(KeyEvent::KeyPress {
            action: KeyAction::Space,
            is_repeat: false,
        });
        for ch in "hai6".chars() {
            engine.handle_key(KeyEvent::KeyPress {
                action: KeyAction::Character(ch),
                is_repeat: false,
            });
        }
        engine.handle_key(KeyEvent::KeyPress {
            action: KeyAction::Space,
            is_repeat: false,
        });
        assert_eq!(engine.buffer().text_before_cursor(), "唔該喺係");
    }
}
