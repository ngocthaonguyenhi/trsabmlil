//! Chinese Mandarin Pinyin `InputMethod` for Pluriaboard.
//!
//! Features a greedy longest-match Pinyin syllable segmenter (`"nihaoshijie"` → `"ni'hao'shi'jie"`),
//! `v` → `ü` normalization (`nv` → `女`, `lv` → `绿`), `.rodata` sorted phrase & single-syllable
//! Hanzi tables (zero startup heap allocations), and partial multi-clause candidate selection
//! (`"nihaoshijie"` → selecting `"你好"` commits `"你好"` and keeps `"shi'jie"` active in preedit).

use pluriaboard_keyboard_engine::{
    Candidate, CandidateKind, ImeCapabilities, ImeDecision, ImeViewContext, InputFieldType,
    InputMethod, InputMethodDescriptor, LogicalKey,
};
use pluriaboard_text_engine::Preedit;

/// Sorted `.rodata` multi-syllable Pinyin phrase lexicon (`(joined_pinyin, &[hanzi])`).
/// Phase 4 extends this with memory-mapped (`mmap`) FST dictionaries.
const PHRASE_LEXICON: &[(&str, &[&str])] = &[
    ("beijing", &["北京"]),
    ("dianhua", &["电话"]),
    ("diannao", &["电脑"]),
    ("duibuqi", &["对不起"]),
    ("feichang", &["非常"]),
    ("gaoxing", &["高兴"]),
    ("gongsi", &["公司"]),
    ("gongzuo", &["工作"]),
    ("hanyu", &["汉语"]),
    ("huanying", &["欢迎"]),
    ("jianpan", &["键盘"]),
    ("jintian", &["今天"]),
    ("keyi", &["可以"]),
    ("laoshi", &["老师"]),
    ("meiguanxi", &["没关系"]),
    ("meiyou", &["没有"]),
    ("mingtian", &["明天"]),
    ("nihao", &["你好"]),
    ("nimen", &["你们"]),
    ("pengyou", &["朋友"]),
    ("shanghai", &["上海"]),
    ("shenme", &["什么"]),
    ("shijian", &["时间"]),
    ("shijie", &["世界"]),
    ("shouji", &["手机"]),
    ("shurufa", &["输入法"]),
    ("tamen", &["他们", "她们"]),
    ("tianqi", &["天气"]),
    ("weishenme", &["为什么"]),
    ("woaini", &["我爱你"]),
    ("women", &["我们"]),
    ("xianzai", &["现在"]),
    ("xiexie", &["谢谢"]),
    ("xihuan", &["喜欢"]),
    ("xuesheng", &["学生"]),
    ("xuexi", &["学习"]),
    ("yuenan", &["越南"]),
    ("zaijian", &["再见"]),
    ("zenme", &["怎么"]),
    ("zhidao", &["知道"]),
    ("zhongguo", &["中国"]),
    ("zhongwen", &["中文"]),
    ("zuotian", &["昨天"]),
];

/// Sorted `.rodata` single-syllable Mandarin Pinyin lexicon (`v` represents `ü`, e.g., `nv`, `lv`).
const SYLLABLE_LEXICON: &[(&str, &[&str])] = &[
    ("a", &["啊", "阿"]),
    ("ai", &["爱", "矮", "哀"]),
    ("an", &["安", "按", "暗"]),
    ("ang", &["昂"]),
    ("ao", &["奥", "傲"]),
    ("ba", &["吧", "八", "把", "爸"]),
    ("bai", &["白", "百", "败"]),
    ("ban", &["半", "办", "班"]),
    ("bang", &["帮", "棒"]),
    ("bao", &["包", "报", "保"]),
    ("bei", &["北", "被", "杯"]),
    ("ben", &["本", "奔"]),
    ("bi", &["比", "笔", "必"]),
    ("bian", &["边", "变", "便"]),
    ("biao", &["表", "标"]),
    ("bie", &["别"]),
    ("bin", &["宾", "滨"]),
    ("bing", &["并", "病", "冰"]),
    ("bo", &["博", "波"]),
    ("bu", &["不", "步", "部"]),
    ("ca", &["擦"]),
    ("cai", &["才", "菜", "猜"]),
    ("can", &["参", "餐"]),
    ("cao", &["草"]),
    ("ce", &["测", "策"]),
    ("cha", &["茶", "查", "差"]),
    ("chang", &["长", "常", "场", "唱"]),
    ("chao", &["超", "朝"]),
    ("che", &["车", "彻"]),
    ("chen", &["陈", "晨"]),
    ("cheng", &["成", "城", "程"]),
    ("chi", &["吃", "持", "迟"]),
    ("chong", &["重", "充"]),
    ("chu", &["出", "初", "处"]),
    ("chuan", &["穿", "船", "传"]),
    ("chuang", &["窗", "床", "创"]),
    ("chun", &["春", "纯"]),
    ("ci", &["次", "词", "此"]),
    ("cong", &["从", "聪"]),
    ("cuo", &["错"]),
    ("da", &["大", "打", "达", "答"]),
    ("dai", &["带", "待", "代"]),
    ("dan", &["但", "单", "蛋"]),
    ("dang", &["当", "党"]),
    ("dao", &["到", "道", "岛"]),
    ("de", &["的", "得", "地"]),
    ("deng", &["等", "灯"]),
    ("di", &["地", "第", "低", "弟"]),
    ("dian", &["点", "电", "店"]),
    ("ding", &["定", "顶"]),
    ("dong", &["东", "懂", "动", "冬"]),
    ("dou", &["都", "豆"]),
    ("du", &["读", "度", "独"]),
    ("duan", &["段", "短", "断"]),
    ("dui", &["对", "队"]),
    ("duo", &["多", "朵"]),
    ("e", &["饿", "恶", "俄"]),
    ("en", &["恩"]),
    ("er", &["二", "儿", "耳"]),
    ("fa", &["发", "法"]),
    ("fan", &["饭", "反", "烦"]),
    ("fang", &["方", "放", "房"]),
    ("fei", &["非", "飞", "费"]),
    ("fen", &["分", "份", "粉"]),
    ("feng", &["风", "封", "峰"]),
    ("fu", &["服", "福", "父", "复"]),
    ("gai", &["该", "改"]),
    ("gan", &["感", "干", "敢"]),
    ("gang", &["刚", "港"]),
    ("gao", &["高", "告"]),
    ("ge", &["个", "歌", "哥"]),
    ("gei", &["给"]),
    ("gen", &["跟", "根"]),
    ("geng", &["更"]),
    ("gong", &["工", "公", "共"]),
    ("gou", &["够", "狗"]),
    ("gu", &["古", "故", "顾"]),
    ("gua", &["瓜", "挂"]),
    ("guai", &["怪", "乖"]),
    ("guan", &["关", "管", "馆"]),
    ("guang", &["光", "广"]),
    ("gui", &["贵", "归"]),
    ("guo", &["国", "过", "果"]),
    ("ha", &["哈"]),
    ("hai", &["还", "海", "孩"]),
    ("han", &["汉", "喊", "寒"]),
    ("hang", &["行", "航"]),
    ("hao", &["好", "号", "毫"]),
    ("he", &["和", "喝", "河"]),
    ("hei", &["黑", "嘿"]),
    ("hen", &["很", "恨"]),
    ("hong", &["红", "宏"]),
    ("hou", &["后", "候"]),
    ("hu", &["湖", "护", "虎"]),
    ("hua", &["话", "花", "画", "化"]),
    ("huai", &["坏", "怀"]),
    ("huan", &["欢", "换", "还"]),
    ("huang", &["黄", "皇"]),
    ("hui", &["会", "回", "灰"]),
    ("huo", &["火", "活", "或"]),
    ("ji", &["机", "几", "己", "记", "级"]),
    ("jia", &["家", "加", "假"]),
    ("jian", &["见", "间", "件", "键"]),
    ("jiang", &["将", "讲", "江"]),
    ("jiao", &["叫", "教", "觉", "脚"]),
    ("jie", &["界", "接", "姐", "节", "解"]),
    ("jin", &["今", "进", "近", "金"]),
    ("jing", &["京", "经", "静", "景"]),
    ("jiu", &["就", "九", "久", "酒"]),
    ("ju", &["句", "局", "举"]),
    ("jue", &["觉", "决", "绝"]),
    ("jun", &["军", "君"]),
    ("ka", &["卡", "咖"]),
    ("kai", &["开", "凯"]),
    ("kan", &["看", "刊"]),
    ("kao", &["考", "靠"]),
    ("ke", &["可", "课", "客", "科"]),
    ("kong", &["空", "恐"]),
    ("kou", &["口"]),
    ("ku", &["苦", "哭", "库"]),
    ("kuai", &["快", "块"]),
    ("kuan", &["宽", "款"]),
    ("kuang", &["况", "框"]),
    ("la", &["啦", "拉", "辣"]),
    ("lai", &["来", "赖"]),
    ("lan", &["蓝", "兰", "懒"]),
    ("lang", &["浪", "狼"]),
    ("lao", &["老", "劳"]),
    ("le", &["了", "乐"]),
    ("lei", &["累", "类", "泪"]),
    ("leng", &["冷"]),
    ("li", &["里", "理", "力", "离", "礼"]),
    ("lian", &["连", "脸", "练"]),
    ("liang", &["两", "亮", "量"]),
    ("liao", &["了", "聊"]),
    ("lie", &["列", "烈"]),
    ("lin", &["林", "临"]),
    ("ling", &["零", "领", "另"]),
    ("liu", &["六", "留", "流"]),
    ("long", &["龙"]),
    ("lou", &["楼"]),
    ("lu", &["路", "录", "陆"]),
    ("luan", &["乱"]),
    ("lun", &["论", "轮"]),
    ("luo", &["落", "罗"]),
    ("lv", &["绿", "律", "旅"]),
    ("lve", &["略"]),
    ("ma", &["吗", "妈", "马"]),
    ("mai", &["买", "卖", "麦"]),
    ("man", &["慢", "满"]),
    ("mang", &["忙", "茫"]),
    ("mao", &["猫", "毛", "帽"]),
    ("me", &["么"]),
    ("mei", &["没", "美", "每", "妹"]),
    ("men", &["们", "门"]),
    ("meng", &["梦", "猛"]),
    ("mi", &["米", "迷", "秘"]),
    ("mian", &["面", "免", "眠"]),
    ("miao", &["秒", "妙"]),
    ("min", &["民", "敏"]),
    ("ming", &["明", "名", "命"]),
    ("mo", &["末", "默", "摸"]),
    ("mu", &["目", "母", "木"]),
    ("na", &["那", "哪", "拿"]),
    ("nai", &["奶", "耐"]),
    ("nan", &["南", "男", "难"]),
    ("nao", &["脑", "闹"]),
    ("ne", &["呢"]),
    ("nei", &["内"]),
    ("neng", &["能"]),
    ("ni", &["你", "尼", "泥"]),
    ("nian", &["年", "念"]),
    ("niang", &["娘"]),
    ("niao", &["鸟"]),
    ("nin", &["您"]),
    ("ning", &["宁"]),
    ("niu", &["牛"]),
    ("nong", &["农", "浓"]),
    ("nu", &["努", "怒"]),
    ("nuan", &["暖"]),
    ("nv", &["女"]),
    ("nve", &["虐"]),
    ("o", &["哦"]),
    ("ou", &["欧", "偶"]),
    ("pa", &["怕", "爬"]),
    ("pai", &["排", "派", "拍"]),
    ("pan", &["盘", "判", "盼"]),
    ("pang", &["旁", "胖"]),
    ("pao", &["跑", "泡"]),
    ("pei", &["陪", "配"]),
    ("pen", &["盆", "喷"]),
    ("peng", &["朋", "碰"]),
    ("pi", &["皮", "批"]),
    ("pian", &["片", "篇", "骗"]),
    ("piao", &["票", "漂"]),
    ("pin", &["品", "贫"]),
    ("ping", &["平", "苹", "瓶"]),
    ("po", &["破", "婆"]),
    ("pu", &["普", "铺"]),
    ("qi", &["起", "七", "期", "气", "器"]),
    ("qian", &["前", "钱", "千"]),
    ("qiang", &["强", "墙"]),
    ("qiao", &["桥", "巧"]),
    ("qie", &["切", "且"]),
    ("qin", &["亲", "琴"]),
    ("qing", &["请", "情", "清", "轻"]),
    ("qiu", &["求", "球", "秋"]),
    ("qu", &["去", "区", "取", "趣"]),
    ("quan", &["全", "权", "劝"]),
    ("que", &["却", "确", "缺"]),
    ("qun", &["群", "裙"]),
    ("ran", &["然", "染"]),
    ("rang", &["让"]),
    ("re", &["热"]),
    ("ren", &["人", "认", "任"]),
    ("ri", &["日"]),
    ("rong", &["容", "荣"]),
    ("rou", &["肉", "柔"]),
    ("ru", &["如", "入"]),
    ("ruan", &["软"]),
    ("ruo", &["若", "弱"]),
    ("sa", &["撒"]),
    ("sai", &["赛"]),
    ("san", &["三", "散", "伞"]),
    ("se", &["色"]),
    ("sha", &["沙", "杀"]),
    ("shan", &["山", "善", "闪"]),
    ("shang", &["上", "商", "伤"]),
    ("shao", &["少", "烧"]),
    ("she", &["社", "设", "舍"]),
    ("shei", &["谁"]),
    ("shen", &["什", "身", "深", "神"]),
    ("sheng", &["生", "声", "省", "胜"]),
    ("shi", &["是", "时", "事", "十", "世", "实"]),
    ("shou", &["手", "收", "受", "首"]),
    ("shu", &["书", "树", "数", "属"]),
    ("shua", &["刷"]),
    ("shuai", &["帅"]),
    ("shuang", &["双", "爽"]),
    ("shui", &["水", "谁", "睡"]),
    ("shun", &["顺"]),
    ("shuo", &["说"]),
    ("si", &["四", "思", "死", "司"]),
    ("song", &["送", "松"]),
    ("su", &["速", "素", "诉"]),
    ("suan", &["算", "酸"]),
    ("sui", &["岁", "随", "虽"]),
    ("sun", &["孙", "损"]),
    ("suo", &["所", "锁"]),
    ("ta", &["他", "她", "它"]),
    ("tai", &["太", "台", "态"]),
    ("tan", &["谈", "弹"]),
    ("tang", &["汤", "糖", "堂"]),
    ("tao", &["桃", "逃", "讨"]),
    ("te", &["特"]),
    ("ti", &["题", "体", "提"]),
    ("tian", &["天", "田", "甜"]),
    ("tiao", &["条", "跳"]),
    ("tie", &["铁", "贴"]),
    ("ting", &["听", "停", "庭"]),
    ("tong", &["同", "通", "痛"]),
    ("tou", &["头", "投"]),
    ("tu", &["图", "土", "突"]),
    ("tuan", &["团"]),
    ("tui", &["推", "退", "腿"]),
    ("tuo", &["脱", "托"]),
    ("wa", &["哇", "娃"]),
    ("wai", &["外", "歪"]),
    ("wan", &["完", "晚", "万", "玩"]),
    ("wang", &["王", "往", "忘", "网"]),
    ("wei", &["为", "位", "未", "味"]),
    ("wen", &["文", "问", "闻", "温"]),
    ("wo", &["我", "握"]),
    ("wu", &["五", "无", "物", "屋"]),
    ("xi", &["西", "喜", "习", "希", "息"]),
    ("xia", &["下", "夏", "吓"]),
    ("xian", &["先", "现", "线", "县"]),
    ("xiang", &["想", "向", "像", "香"]),
    ("xiao", &["小", "笑", "校", "效"]),
    ("xie", &["谢", "写", "些", "鞋"]),
    ("xin", &["心", "新", "信"]),
    ("xing", &["行", "星", "姓", "兴"]),
    ("xiong", &["兄", "熊"]),
    ("xiu", &["修", "休", "秀"]),
    ("xu", &["需", "许", "续"]),
    ("xuan", &["选", "宣"]),
    ("xue", &["学", "雪", "血"]),
    ("xun", &["寻", "训"]),
    ("ya", &["呀", "压", "牙"]),
    ("yan", &["眼", "言", "演", "颜"]),
    ("yang", &["样", "阳", "羊"]),
    ("yao", &["要", "药", "摇"]),
    ("ye", &["也", "夜", "业", "页"]),
    ("yi", &["一", "以", "已", "意", "义"]),
    ("yin", &["因", "音", "银"]),
    ("ying", &["应", "影", "英", "迎"]),
    ("yong", &["用", "永", "勇"]),
    ("you", &["有", "又", "友", "右", "游"]),
    ("yu", &["语", "于", "雨", "鱼", "玉"]),
    ("yuan", &["远", "元", "原", "员", "院"]),
    ("yue", &["月", "越", "约", "乐"]),
    ("yun", &["云", "运", "允"]),
    ("za", &["杂"]),
    ("zai", &["在", "再", "载"]),
    ("zan", &["咱", "赞"]),
    ("zao", &["早", "造"]),
    ("ze", &["则", "责"]),
    ("zen", &["怎"]),
    ("zeng", &["增", "曾"]),
    ("zha", &["扎", "炸"]),
    ("zhai", &["摘", "宅"]),
    ("zhan", &["站", "战", "展"]),
    ("zhang", &["张", "长", "章"]),
    ("zhao", &["找", "照", "着"]),
    ("zhe", &["这", "着", "者"]),
    ("zhen", &["真", "阵", "针"]),
    ("zheng", &["正", "整", "政", "证"]),
    ("zhi", &["之", "知", "只", "直", "指"]),
    ("zhong", &["中", "重", "种", "钟"]),
    ("zhou", &["周", "州"]),
    ("zhu", &["住", "主", "注", "祝"]),
    ("zhua", &["抓"]),
    ("zhuan", &["转", "专"]),
    ("zhuang", &["装", "状"]),
    ("zhui", &["追"]),
    ("zhun", &["准"]),
    ("zhuo", &["桌", "捉"]),
    ("zi", &["字", "子", "自"]),
    ("zong", &["总", "宗"]),
    ("zou", &["走"]),
    ("zu", &["组", "足", "族"]),
    ("zui", &["最", "嘴", "醉"]),
    ("zun", &["尊"]),
    ("zuo", &["做", "作", "坐", "左"]),
];

#[derive(Debug, Clone)]
struct SyllableSpan {
    /// Syllable normalized with `v` for lookup (e.g. `"nv"`).
    text: String,
    /// End byte index in `raw_input` consumed through this syllable.
    raw_end: usize,
}

#[derive(Debug, Clone)]
struct RankedCandidate {
    candidate: Candidate,
    consumed_raw_bytes: usize,
}

/// Segment raw Pinyin letters + optional `'` separators into longest-matching Mandarin syllables.
fn segment_pinyin(raw: &str) -> Vec<SyllableSpan> {
    let bytes = raw.as_bytes();
    let mut spans = Vec::new();
    let mut pos = 0;

    while pos < bytes.len() {
        if bytes[pos] == b'\'' {
            pos += 1;
            continue;
        }

        // Next explicit apostrophe caps how far a single syllable may match (`xi'an` -> `xi` + `an`).
        let max_end = raw[pos..]
            .find('\'')
            .map_or(bytes.len(), |rel| pos + rel)
            .min(pos + 6);

        let mut matched: Option<(usize, &str)> = None;
        for end in (pos + 1..=max_end).rev() {
            let slice = &raw[pos..end];
            if SYLLABLE_LEXICON
                .binary_search_by_key(&slice, |&(syl, _)| syl)
                .is_ok()
            {
                matched = Some((end, slice));
                break;
            }
        }

        if let Some((end, syl)) = matched {
            let mut raw_end = end;
            if raw_end < bytes.len() && bytes[raw_end] == b'\'' {
                raw_end += 1;
            }
            spans.push(SyllableSpan {
                text: syl.to_owned(),
                raw_end,
            });
            pos = raw_end;
        } else {
            // Partial / incomplete syllable prefix (e.g., `"zh"` while typing `"zhong"`).
            let next_pos = pos + 1;
            spans.push(SyllableSpan {
                text: raw[pos..next_pos].to_owned(),
                raw_end: next_pos,
            });
            pos = next_pos;
        }
    }

    spans
}

fn format_display_syllable(syl: &str) -> String {
    syl.replace('v', "ü")
}

/// Chinese Mandarin Pinyin `InputMethod`.
#[derive(Debug, Clone)]
pub struct PinyinInputMethod {
    descriptor: InputMethodDescriptor,
    raw_input: String,
    cached_preedit: Option<Preedit>,
    ranked: Vec<RankedCandidate>,
}

impl Default for PinyinInputMethod {
    fn default() -> Self {
        Self::new()
    }
}

impl PinyinInputMethod {
    pub fn new() -> Self {
        Self {
            descriptor: InputMethodDescriptor {
                id: "zh.pinyin".to_owned(),
                language_tag: "zh-Hans".to_owned(),
                display_name: "中文 (拼音)".to_owned(),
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
        let spans = segment_pinyin(&self.raw_input);
        let preedit_text = spans
            .iter()
            .map(|s| format_display_syllable(&s.text))
            .collect::<Vec<_>>()
            .join("'");
        let preedit = Preedit::at_end(preedit_text);

        let mut ranked = Vec::new();

        // 1. Multi-syllable phrase matches from longest prefix down to 2 syllables.
        for count in (2..=spans.len()).rev() {
            let joined: String = spans[..count].iter().map(|s| s.text.as_str()).collect();
            let consumed = spans[count - 1].raw_end;
            let annotation = spans[..count]
                .iter()
                .map(|s| format_display_syllable(&s.text))
                .collect::<Vec<_>>()
                .join("'");

            if let Ok(idx) = PHRASE_LEXICON.binary_search_by_key(&joined.as_str(), |&(k, _)| k) {
                for &phrase in PHRASE_LEXICON[idx].1 {
                    ranked.push(RankedCandidate {
                        candidate: Candidate {
                            text: phrase.to_owned(),
                            annotation: Some(annotation.clone()),
                            kind: CandidateKind::Conversion,
                        },
                        consumed_raw_bytes: consumed,
                    });
                }
            }
        }

        // 2. First-syllable exact and prefix matches.
        if let Some(first) = spans.first() {
            if let Ok(idx) =
                SYLLABLE_LEXICON.binary_search_by_key(&first.text.as_str(), |&(k, _)| k)
            {
                let annot = format_display_syllable(&first.text);
                for &ch in SYLLABLE_LEXICON[idx].1 {
                    ranked.push(RankedCandidate {
                        candidate: Candidate {
                            text: ch.to_owned(),
                            annotation: Some(annot.clone()),
                            kind: CandidateKind::Conversion,
                        },
                        consumed_raw_bytes: first.raw_end,
                    });
                }
            } else {
                // Prefix completions when user typed initial consonant(s) like `"zh"`.
                let mut prefix_end = 0;
                let mut prefix_syl = String::new();
                for span in &spans {
                    prefix_syl.push_str(&span.text);
                    prefix_end = span.raw_end;
                }
                for &(syl, chars) in SYLLABLE_LEXICON {
                    if syl.starts_with(&prefix_syl) {
                        if let Some(&first_hanzi) = chars.first() {
                            ranked.push(RankedCandidate {
                                candidate: Candidate {
                                    text: first_hanzi.to_owned(),
                                    annotation: Some(format_display_syllable(syl)),
                                    kind: CandidateKind::Completion,
                                },
                                consumed_raw_bytes: prefix_end,
                            });
                        }
                        if ranked.len() >= 8 {
                            break;
                        }
                    }
                }
            }
        }

        // 3. Raw ASCII fallback at tail of candidate bar.
        if !self.raw_input.is_empty() {
            ranked.push(RankedCandidate {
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
        if self.is_composing() && ('1'..='9').contains(&ch) {
            let idx = (ch as usize) - ('1' as usize);
            if let Some(decision) = self.apply_selection(idx) {
                return decision;
            }
        }

        if ch.is_ascii_alphabetic() || (ch == '\'' && self.is_composing()) {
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

impl InputMethod for PinyinInputMethod {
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
                    // Enter commits raw Latin letters directly (standard Pinyin IME convention).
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
    fn lexicons_are_strictly_sorted_for_binary_search() {
        for pair in PHRASE_LEXICON.windows(2) {
            assert!(
                pair[0].0 < pair[1].0,
                "PHRASE_LEXICON out of order: '{}' >= '{}'",
                pair[0].0,
                pair[1].0
            );
        }
        for pair in SYLLABLE_LEXICON.windows(2) {
            assert!(
                pair[0].0 < pair[1].0,
                "SYLLABLE_LEXICON out of order: '{}' >= '{}'",
                pair[0].0,
                pair[1].0
            );
        }
    }

    #[test]
    fn pinyin_segmentation_partial_commit_and_umlaut_v_conversion() {
        let mut engine = PluriaboardEngine::with_components(
            Box::new(GraphemeTextBuffer::default()),
            Box::new(PinyinInputMethod::new()),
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

        let mut last_eff = None;
        for ch in "nihaoshijie".chars() {
            last_eff = Some(engine.handle_key(KeyEvent::KeyPress {
                action: KeyAction::Character(ch),
                is_repeat: false,
            }));
        }
        assert_eq!(
            engine.buffer().preedit().map(|p| p.text.as_str()),
            Some("ni'hao'shi'jie")
        );
        let cands = last_eff.unwrap().candidates.unwrap();
        assert_eq!(cands[0].text, "你好");

        // First Space partially commits "你好" and advances preedit to "shi'jie" -> top candidate "世界"!
        let partial = engine.handle_key(KeyEvent::KeyPress {
            action: KeyAction::Space,
            is_repeat: false,
        });
        assert!(partial.ui_state.is_composing);
        assert_eq!(engine.buffer().text_before_cursor(), "你好");
        assert_eq!(
            engine.buffer().preedit().map(|p| p.text.as_str()),
            Some("shi'jie")
        );
        assert_eq!(partial.candidates.unwrap()[0].text, "世界");

        // Second Space commits "世界" and finishes composition.
        let done = engine.handle_key(KeyEvent::KeyPress {
            action: KeyAction::Space,
            is_repeat: false,
        });
        assert!(!done.ui_state.is_composing);
        assert_eq!(engine.buffer().text_before_cursor(), "你好世界");

        // `nv` -> preedit `nü`, candidate `女`.
        for ch in "nv".chars() {
            engine.handle_key(KeyEvent::KeyPress {
                action: KeyAction::Character(ch),
                is_repeat: false,
            });
        }
        assert_eq!(engine.buffer().preedit().map(|p| p.text.as_str()), Some("nü"));
        engine.handle_key(KeyEvent::KeyPress {
            action: KeyAction::Space,
            is_repeat: false,
        });
        assert_eq!(engine.buffer().text_before_cursor(), "你好世界女");
    }
}
