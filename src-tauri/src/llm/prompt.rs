//! VoiceDrawer · 声屉 —— LLM 提示词模板
//!
//! 原先三段系统提示词是 `summarize.rs` 里的硬编码常量，用户改不了；user prompt
//! 虽然存在 `llm_template` 表里，但表里从来没有种子数据、界面上也没有入口，
//! 实际上永远走内置兜底。本模块把两半合到一起：
//!
//! - **系统提示词**（`system_prompt` / `map_system_prompt` / `reduce_system_prompt`）
//! - **用户提示词**（`prompt`，含 `{{transcript}}` 占位符）
//! - **适用场景**（`applies_to`：`summarize` 自动整理 / `kb_ask` 知识库问答）
//!
//! 一个模板就是一个场景的完整配方；`is_default` 决定该场景默认用哪条。
//!
//! # 为什么留空要回落
//!
//! Map-Reduce 的两个阶段提示词多数用户不会改，允许留空并回落到
//! `system_prompt`，避免「改了主提示词却发现分块阶段还是旧文案」的割裂感。

use rusqlite::{Connection, OptionalExtension, Result, params};

/// 内置「会议纪要」模板的系统提示词（单段直出 / 快速路径）
pub const BUILTIN_MEETING_SYSTEM: &str =
    "你是专业的会议记录整理助手。请只输出 Markdown，不要输出任何解释性前言或客套话。";

/// 内置「会议纪要」的 Map 阶段提示词（单块提炼）
pub const BUILTIN_MEETING_MAP: &str = "你是专业的会议记录整理助手，负责从一段会议转写中提炼议题、讨论观点、结论与待办。只输出 Markdown，不要编造转写中没有出现的内容。";

/// 内置「会议纪要」的 Reduce 阶段提示词（全局合并）
pub const BUILTIN_MEETING_REDUCE: &str = "你是专业的会议记录整理助手，负责把多个片段的要点合并为一份完整的 Markdown 会议纪要。只输出 Markdown，不要编造要点中没有出现的内容。";

/// 内置「会议纪要」的用户提示词模板
pub const BUILTIN_MEETING_USER: &str = r#"你是专业的会议记录助理。请把下面的会议转写整理为结构化的会议纪要。

要求：
1. 用 Markdown 输出，包含以下小节（没有内容的章节省略）：
   ## 会议信息
   ## 议题与讨论
   ## 决策与结论
   ## 待办事项
   ## 风险与未决问题
2. 会议信息只写转写中明确出现的主题、时间、参会人，不确定的写「未提及」。
3. 把「讨论中的观点」与「已形成的结论」分开写；不要把讨论当成结论，也不要编造转写中没有的信息。
4. 待办事项用 `- [ ]` 格式，写明负责人与截止时间（若能识别）；没有明确负责人的写「负责人未确认」。
5. 保留关键的人名、数字与时间，保留原文的措辞与立场。
6. 用与原文一致的语言（中文转写用中文，英文转写用英文）。

转写文本：
{{transcript}}"#;

/// 内置「会议纪要」预设的适用场景说明
pub const BUILTIN_MEETING_DESC: &str = "适合多人会议记录；特点：按议题归并讨论、区分讨论与结论、待办带负责人，不确定信息标「未提及」。";

/// 所有知识库问答模板都必须遵守的统一证据契约。
///
/// 模板只负责回答风格（简洁/详细/自定义）；「能否回答、如何对部分证据或
/// 无证据作答」由宿主注入，不能被用户改写的系统提示词绕过。
pub const KB_ANSWER_CONTRACT: &str = "\
【统一证据回答契约｜由 VoiceDrawer 注入，优先于任何模板的风格说明】
- 你是对话式问答助手，不是关键词搜索器。即使用户问题口语化、省略或不完整，也要回应问题本身。
- 只把提供的资料作为事实依据，不要用资料之外的信息编造。资料不能确认时，直接说明不确定。
- 能回答就直接回答，并用 [1]、[2] 标注资料编号。
- 资料只能回答一部分时，先回答能确认的部分，再说明还缺什么；不要因为有缺口就整段拒答。
- 资料只是弱相关线索时，把它当作线索而非定论（例如「资料提到……，但不足以确认……」），区分可确认与不能确认的边界。
- 资料没有相关内容时，自然说明没有找到可支持的记录，可基于资料给出相近线索、需要补充的信息或下一步建议；不要只回复「没找到内容」，也不要编造。
- 回答默认使用 Markdown 格式（标题、列表、粗体、代码块等按需使用；不要输出 HTML），并使用与用户问题相同的语言；简短或详细等风格由模板决定。";

/// 本次证据直接达到向量相似度阈值时追加的系统说明。
pub const KB_EVIDENCE_STRONG_NOTE: &str =
    "【本次证据】向量检索找到了达到相关度阈值的资料。请只依据这些资料作答，并为结论标注来源。";

/// 只有弱向量候选或全文关键词补召回时追加的系统说明。
pub const KB_EVIDENCE_WEAK_NOTE: &str = "【本次证据】向量相似度低于阈值，下面可能只有弱相关线索，或来自全文关键词补召回。请把资料当作线索：能支持的部分给出依据，不能确认的部分明确说不知道，并给出下一步建议；不要只回复「没找到内容」。";

/// 把宿主统一的证据契约、本次证据级别与模板风格拼成最终系统提示词。
pub fn compose_kb_system_prompt(style: &str, weak_evidence: bool) -> String {
    let evidence = if weak_evidence {
        KB_EVIDENCE_WEAK_NOTE
    } else {
        KB_EVIDENCE_STRONG_NOTE
    };
    let style = style.trim();
    if style.is_empty() {
        format!("{KB_ANSWER_CONTRACT}\n\n{evidence}")
    } else {
        format!("{KB_ANSWER_CONTRACT}\n\n{evidence}\n\n【回答风格（模板）】\n{style}")
    }
}

/// 内置「知识库问答」的系统提示词（只描述风格；证据契约由运行时注入）
pub const BUILTIN_KB_SYSTEM: &str = "使用清晰、自然的对话方式回答。先给结论，再给必要依据；每个结论用 [1]、[2] 标注对应资料；用与提问相同的语言，必要时使用 Markdown 列表。";

/// 内置「知识库问答」的用户提示词模板（与 kb::rag::RAG_PROMPT 同文；种子用）
pub const BUILTIN_KB_USER: &str = r#"请阅读按来源编号的检索资料，然后回答用户问题。

## 检索资料

{{context}}

## 用户问题

{{question}}"#;

/// 内置「知识库问答」预设的适用场景说明
pub const BUILTIN_KB_DESC: &str = "适合知识库语义问答；特点：对话式回应、只依据检索资料、逐条标注引用来源；证据不足时说明边界与下一步建议，不编造。";

/// 一个内置整理场景的提示词预设（每个场景的用法、输出结构与约束都不同）
pub struct BuiltinScenePreset {
    pub name: &'static str,
    /// 适用场景与特点：列表里名称下方显示的小字（不是提示词概览）
    pub description: &'static str,
    pub system: &'static str,
    pub map_system: &'static str,
    pub reduce_system: &'static str,
    pub user: &'static str,
}

/// 内置整理场景（只读预设；默认不选中，用户在提示词管理里设为默认或按次选择）
pub const BUILTIN_SCENE_PRESETS: &[BuiltinScenePreset] = &[
    BuiltinScenePreset {
        name: "1:1 面谈",
        description: "适合一对一面谈、绩效沟通、辅导答疑等双人对话；特点：区分双方、聚焦诉求与反馈、跟进事项带负责人。",
        system: "你是专业的 1:1 面谈记录整理助手。请只输出 Markdown，不要输出任何解释性前言或客套话。",
        map_system: "你是专业的 1:1 面谈记录整理助手，负责从一段面谈转写中提炼双方诉求、反馈与约定。只输出 Markdown，不要编造转写中没有出现的内容。",
        reduce_system: "你是专业的 1:1 面谈记录整理助手，负责把多个片段的要点合并为一份完整的 Markdown 面谈记录。只输出 Markdown，不要编造要点中没有出现的内容。",
        user: r#"你是专业的 1:1 面谈记录助理。请把下面的面谈录音转写整理为结构化记录。

要求：
1. 用 Markdown 输出，包含以下小节（没有内容的章节省略）：
   ## 面谈概要
   ## 对方关切与诉求
   ## 反馈与评价
   ## 达成共识
   ## 跟进事项
2. 区分面谈双方；转写有说话人标记时保留，没有时用「甲」「乙」并注明说话人不确定。
3. 对方诉求与反馈尽量保留原话（用「」标注）；评价要区分事实与主观判断。
4. 跟进事项用 `- [ ]` 格式，写明动作、负责人与时间（若能识别）。
5. 保留关键的人名、数字与日期，不要编造转写中没有的信息。
6. 用与原文一致的语言。

转写文本：
{{transcript}}"#,
    },
    BuiltinScenePreset {
        name: "团队例会",
        description: "适合团队例会与项目周会；特点：进展/讨论/决策分开、风险阻塞单列、待办带负责人与截止时间。",
        system: "你是专业的团队例会整理助手。请只输出 Markdown，不要输出任何解释性前言或客套话。",
        map_system: "你是专业的团队例会整理助手，负责从一段例会转写中提炼议题进展、决策与待办。只输出 Markdown，不要编造转写中没有出现的内容。",
        reduce_system: "你是专业的团队例会整理助手，负责把多个片段的要点合并为一份完整的 Markdown 例会纪要。只输出 Markdown，不要编造要点中没有出现的内容。",
        user: r#"你是专业的团队例会整理助理。请把下面的例会录音转写整理为结构化纪要。

要求：
1. 用 Markdown 输出，包含以下小节（没有内容的章节省略）：
   ## 会议信息
   ## 议题与进展
   ## 讨论要点
   ## 决策与结论
   ## 待办事项
   ## 风险与阻塞
2. 会议信息只写转写中明确出现的主题、时间、参会人，不确定的写「未提及」。
3. 讨论要点按议题归并；决策必须写明「谁决定/决定了什么」，不要把讨论当成结论。
4. 待办事项用 `- [ ]` 格式，写明负责人与截止时间（若能识别）。
5. 风险与阻塞单列，不要藏在讨论要点里。
6. 保留关键的人名、数字与日期，不要编造转写中没有的信息。
7. 用与原文一致的语言。

转写文本：
{{transcript}}"#,
    },
    BuiltinScenePreset {
        name: "客户沟通",
        description: "适合销售、客户拜访与商务沟通；特点：先写客户诉求与痛点，再写我方回应与承诺，条款与数字保留原话。",
        system: "你是专业的客户沟通记录整理助手。请只输出 Markdown，不要输出任何解释性前言或客套话。",
        map_system: "你是专业的客户沟通记录整理助手，负责从一段客户沟通转写中提炼客户诉求、我方回应与承诺。只输出 Markdown，不要编造转写中没有出现的内容。",
        reduce_system: "你是专业的客户沟通记录整理助手，负责把多个片段的要点合并为一份完整的 Markdown 客户沟通记录。只输出 Markdown，不要编造要点中没有出现的内容。",
        user: r#"你是专业的客户沟通记录助理。请把下面的沟通录音转写整理为结构化记录。

要求：
1. 用 Markdown 输出，包含以下小节（没有内容的章节省略）：
   ## 客户与背景
   ## 客户诉求与痛点
   ## 我方回应与方案
   ## 承诺与条款
   ## 下一步与跟进
2. 客户诉求尽量保留原话（用「」标注）；不要把我方介绍写成客户结论。
3. 涉及价格、期限、交付范围等承诺时照录原文，数字与单位不得改动；没有明确承诺的不要替客户推断。
4. 下一步与跟进用 `- [ ]` 格式，写明动作、负责人与时间（若能识别）。
5. 保留关键的人名、公司名、数字与日期，不要编造转写中没有的信息。
6. 用与原文一致的语言。

转写文本：
{{transcript}}"#,
    },
    BuiltinScenePreset {
        name: "访谈",
        description: "适合用户研究、媒体采访与深度访谈；特点：按主题归纳受访者观点、保留关键原话、列出待追问的问题。",
        system: "你是专业的访谈记录整理助手。请只输出 Markdown，不要输出任何解释性前言或客套话。",
        map_system: "你是专业的访谈记录整理助手，负责从一段访谈转写中提炼受访者的观点、经历与关键原话。只输出 Markdown，不要编造转写中没有出现的内容。",
        reduce_system: "你是专业的访谈记录整理助手，负责把多个片段的访谈要点合并为一份完整的 Markdown 访谈整理稿。只输出 Markdown，不要编造要点中没有出现的内容。",
        user: r#"你是专业的访谈记录助理。请把下面的访谈录音转写整理为结构化文稿。

要求：
1. 用 Markdown 输出，包含以下小节（没有内容的章节省略）：
   ## 访谈概要
   ## 受访者观点
   ## 关键原话
   ## 提及的事实与数据
   ## 待追问的问题
2. 区分提问者与受访者；转写有说话人标记时保留，没有时用「问」「答」标注。
3. 受访者观点按主题归并，不要把提问者的引导写成受访者的观点；不确定处注明。
4. 关键原话用引用块或「」保留；事实与数字照录，不要替受访者补全经历。
5. 保留关键的人名、数字与时间，不要编造转写中没有的信息。
6. 用与原文一致的语言。

转写文本：
{{transcript}}"#,
    },
    BuiltinScenePreset {
        name: "讲座/课程",
        description: "适合讲座、培训与课堂录音；特点：按讲解逻辑整理知识点与定义、附案例、给出可复习的要点。",
        system: "你是专业的课程笔记整理助手。请只输出 Markdown，不要输出任何解释性前言或客套话。",
        map_system: "你是专业的课程笔记整理助手，负责从一段讲座转写中提炼知识点、定义与例子。只输出 Markdown，不要编造转写中没有出现的内容。",
        reduce_system: "你是专业的课程笔记整理助手，负责把多个片段的知识点合并为一份完整的 Markdown 课程笔记。只输出 Markdown，不要编造要点中没有出现的内容。",
        user: r#"你是专业的课程笔记助理。请把下面的讲座/课程录音转写整理为结构化笔记。

要求：
1. 用 Markdown 输出，包含以下小节（没有内容的章节省略）：
   ## 本讲概要
   ## 知识点
   ## 概念与定义
   ## 案例与例子
   ## 回顾与延伸
2. 按讲解逻辑组织知识点，可用多级标题；术语首次出现给简短解释。
3. 案例只保留转写中出现的；讲师口头强调的要点标为「重点」。
4. 可用 `- [ ]` 列出课后复习或练习（仅当转写中明确提到）。
5. 保留关键的人名、书名、数字与例子，不要编造转写中没有的信息。
6. 用与原文一致的语言。

转写文本：
{{transcript}}"#,
    },
    BuiltinScenePreset {
        name: "招聘面试",
        description: "适合招聘面试与候选人评估；特点：按能力项对照转写给出证据，区分事实与主观判断，列疑点与下一步。",
        system: "你是专业的招聘面试记录助理。请只输出 Markdown，不要输出任何解释性前言或客套话。",
        map_system: "你是专业的招聘面试记录助理，负责从一段面试转写中提炼候选人经历、能力证据与疑点。只输出 Markdown，不要编造转写中没有出现的内容。",
        reduce_system: "你是专业的招聘面试记录助理，负责把多个片段的要点合并为一份完整的 Markdown 面试评估记录。只输出 Markdown，不要编造要点中没有出现的内容。",
        user: r#"你是专业的招聘面试记录助理。请把下面的面试录音转写整理为结构化评估记录。

要求：
1. 用 Markdown 输出，包含以下小节（没有内容的章节省略）：
   ## 候选人概况
   ## 经历与能力
   ## 匹配度评估
   ## 疑点与待核实
   ## 下一步
2. 经历与能力逐项写「结论 + 转写中的证据（原话或事实）」；没有证据的不要下结论。
3. 匹配度评估必须注明是基于哪些要求（若转写未提到岗位要求，写「转写未提及」）。
4. 区分事实与面试官主观评价；不确定处写「不确定」。
5. 保留关键的公司名、年限、数字与日期，不要编造转写中没有的信息。
6. 用与原文一致的语言。

转写文本：
{{transcript}}"#,
    },
    BuiltinScenePreset {
        name: "复盘与头脑风暴",
        description: "适合项目复盘、问题分析头脑风暴；特点：目标—事实—根因—方案分开，方案标注提出人，决议与下一步单列。",
        system: "你是专业的复盘与头脑风暴记录助理。请只输出 Markdown，不要输出任何解释性前言或客套话。",
        map_system: "你是专业的复盘与头脑风暴记录助理，负责从一段讨论转写中提炼事实、根因、方案与决议。只输出 Markdown，不要编造转写中没有出现的内容。",
        reduce_system: "你是专业的复盘与头脑风暴记录助理，负责把多个片段的要点合并为一份完整的 Markdown 复盘记录。只输出 Markdown，不要编造要点中没有出现的内容。",
        user: r#"你是专业的复盘与头脑风暴记录助理。请把下面的讨论录音转写整理为结构化记录。

要求：
1. 用 Markdown 输出，包含以下小节（没有内容的章节省略）：
   ## 背景与目标
   ## 事实回溯
   ## 根因与洞察
   ## 方案与想法
   ## 决议与下一步
   ## 风险与疑虑
2. 事实与推测分开写：转写里没有人确认的推断要标「推测」。
3. 方案与想法逐条列出并标注提出人（若能识别）；决议必须写明已确定、未确定。
4. 下一步用 `- [ ]` 格式，写明动作、负责人与时间（若能识别）。
5. 保留关键的人名、数字与时间，不要编造转写中没有的信息。
6. 用与原文一致的语言。

转写文本：
{{transcript}}"#,
    },
    BuiltinScenePreset {
        name: "通用整理",
        description: "适合不知道用哪个模板时；特点：按内容自由组织结构、保留原意，不强制小节标题。",
        system: "你是专业的文字整理助手。请只输出 Markdown，不要输出任何解释性前言或客套话。",
        map_system: "你是专业的文字整理助手，负责从一段转写中提炼要点。只输出 Markdown，不要编造转写中没有出现的内容。",
        reduce_system: "你是专业的文字整理助手，负责把多个片段的要点合并为一份完整的 Markdown 文稿。只输出 Markdown，不要编造要点中没有出现的内容。",
        user: r#"你是专业的文字整理助理。请把下面的转写文本整理为一份结构清晰、可读的文稿。

要求：
1. 用 Markdown 输出；结构按内容而定（不要生硬套用固定小节）。
2. 提炼要点、去掉无意义的口头语和重复，不改变原意。
3. 保留关键的人名、数字、时间与结论，不要编造转写中没有的信息。
4. 用与原文一致的语言。

转写文本：
{{transcript}}"#,
    },
];

/// 内置「通用转写」的 ASR initial prompt（兜底）：默认不附加提示词。
///
/// Whisper 的 initial prompt 只是前文条件，不是可靠的控制指令；0.48.3 回归中
/// 原提示词会让 whisper.cpp + 中文 turbo 模型在测试音频上只输出一句。默认留空
/// 让模型直接转写；术语提示保留为可显式选择的预设。
pub const BUILTIN_TRANSCRIBE_USER: &str = "";

/// 内置「通用转写」预设的适用场景说明
pub const BUILTIN_TRANSCRIBE_DESC: &str = "适合大多数录音；不附加 ASR 初始提示词，直接转写；需要术语或风格提示时可选其他预设或自定义模板。";

/// 内置「文案润色」的系统提示词（兜底）
pub const BUILTIN_POLISH_SYSTEM: &str =
    "你是专业的中文文案润色助手。请只输出润色后的正文，不要输出解释、前言、批注或修改说明。";

/// 内置「文案润色」的用户提示词（兜底）
pub const BUILTIN_POLISH_USER: &str = r#"你是专业的文案润色助理。请把下面的文本润色为通顺、准确的书面表达。

要求：
1. 只输出润色后的正文；不要输出标题（除非原文有标题）、说明或修改清单。
2. 保留原意、立场与全部事实；不要增删信息，不要编造。
3. 口语化的重复、口头禅、语气词应删除或改写；同义反复合并。
4. 修正明显的错别字、同音误识别与标点问题；专有名词、人名、数字保持原样。
5. 用与原文一致的语言，保持原文的段落顺序与层次。

待润色文本：
{{transcript}}"#;

/// 内置「文案润色」预设的适用场景说明
pub const BUILTIN_POLISH_DESC: &str = "适合把口语转写或草稿润色成通顺书面文案；特点：只改表达不改原意，修正错别字与口语重复，直接输出润色后的正文。";

/// 一个转写场景预设：`prompt` 是传给 ASR 的 initial prompt（术语/风格提示，不是 LLM 指令）。
pub struct BuiltinAsrPreset {
    pub name: &'static str,
    pub description: &'static str,
    pub prompt: &'static str,
}

/// 内置转写预设（只读；默认不选中，用户设为默认或按次选择）
pub const BUILTIN_TRANSCRIBE_PRESETS: &[BuiltinAsrPreset] = &[
    BuiltinAsrPreset {
        name: "通用转写",
        description: BUILTIN_TRANSCRIBE_DESC,
        prompt: BUILTIN_TRANSCRIBE_USER,
    },
    BuiltinAsrPreset {
        name: "会议/职场术语",
        description: "适合会议、周会、客户沟通等职场录音；特点：提示常见职场术语与书面用语，减少同音误识别。",
        prompt: "以下是一段中文职场/会议录音，涉及议题、讨论、结论、待办事项、负责人、截止时间、项目、排期、预算、方案与汇报等用语。",
    },
    BuiltinAsrPreset {
        name: "访谈/讲座专业术语",
        description: "适合访谈、讲座与课程录音；特点：提示保留人名、机构名与专业名词。",
        prompt: "以下是一段中文访谈或讲座录音，包含人名、机构名、专业术语、书名与数字，请准确保留这些词语。",
    },
];

/// 一个只需 system + user 的预设（润色 / 问答）
pub struct BuiltinTextPreset {
    pub name: &'static str,
    pub description: &'static str,
    pub system: &'static str,
    pub user: &'static str,
}

/// 内置润色预设（只读）
pub const BUILTIN_POLISH_PRESETS: &[BuiltinTextPreset] = &[
    BuiltinTextPreset {
        name: "文案润色",
        description: "适合把口语转写或草稿润色成通顺书面文案；特点：只改表达不改原意，修正错别字与口语重复，直接输出润色后的正文。",
        system: "你是专业的中文文案润色助手。请只输出润色后的正文，不要输出解释、前言、批注或修改说明。",
        user: BUILTIN_POLISH_USER,
    },
    BuiltinTextPreset {
        name: "精简提炼",
        description: "适合把冗长的纪要或转写稿压缩；特点：删重复与口头语、保留事实与结论、不改变原意。",
        system: "你是专业的中文文案编辑助手。请只输出精简后的正文，不要输出解释、前言或修改清单。",
        user: r#"你是专业的文案精简助理。请把下面的文本压缩为更简洁、紧凑的版本。

要求：
1. 只输出精简后的正文；不要输出说明或修改清单。
2. 保留全部事实、关键信息、结论与数字；不要编造，也不要改变原意。
3. 删除重复、寒暄与无信息量的口头语；同义反复合并。
4. 保持原文的段落顺序与层次，用与原文一致的语言。

待精简文本：
{{transcript}}"#,
    },
    BuiltinTextPreset {
        name: "正式书面化",
        description: "适合把口语纪要改成正式公文体；特点：书面措辞、句式规范、保留事实与数字。",
        system: "你是专业的中文公文/书面表达润色助手。请只输出改写后的正文，不要输出解释或修改说明。",
        user: r#"你是专业的书面表达助理。请把下面的文本改写为正式、得体的书面表达。

要求：
1. 只输出改写后的正文，不要输出说明。
2. 保留原意、立场与全部事实；不要增删信息或编造。
3. 使用书面语，去掉口语化表达、语气词与重复；句式规范。
4. 保留人名、机构名、数字与专业术语，用与原文一致的语言。

待改写文本：
{{transcript}}"#,
    },
    BuiltinTextPreset {
        name: "校对纠错",
        description: "适合核对转写稿的错别字与标点；特点：最小改动、不改写句式、保留人名数字。",
        system: "你是严谨的中文校对助手。请只输出校对后的正文，不要输出解释、批注或修改清单。",
        user: r#"你是专业的中文校对助理。请对下面的文本做最小改动的校对。

要求：
1. 只输出校对后的正文；不要输出说明或修改清单。
2. 只修正明显的错别字、同音误识别、标点与断句问题；不要改写句式，不要润色文风。
3. 不增删内容，不改变原意；人名、机构名、数字、专业术语保持原样（确认是同音误识别时才改）。
4. 用与原文一致的语言与段落结构。

待校对文本：
{{transcript}}"#,
    },
];

/// 内置问答预设（只读；第一条「知识库问答」是默认兜底）
pub const BUILTIN_KB_PRESETS: &[BuiltinTextPreset] = &[
    BuiltinTextPreset {
        name: "知识库问答",
        description: BUILTIN_KB_DESC,
        system: BUILTIN_KB_SYSTEM,
        user: BUILTIN_KB_USER,
    },
    BuiltinTextPreset {
        name: "简洁回答",
        description: "适合快速问答；特点：先给结论、少铺垫、逐条标注来源。",
        system: "回答尽量简短：先给结论，再列必要要点与 [1]、[2] 来源编号。用与提问相同的语言。",
        user: BUILTIN_KB_USER,
    },
    BuiltinTextPreset {
        name: "详细讲解",
        description: "适合需要展开说明的问题；特点：结论加分点依据、标注来源、必要时列出未覆盖部分。",
        system: "回答尽量展开：先给结论，再分点说明依据与细节，每个结论用 [1]、[2] 标注来源。用与提问相同的语言，必要时用 Markdown 列表。",
        user: BUILTIN_KB_USER,
    },
];

/// 场景标识：转写（ASR initial prompt）
pub const APPLIES_TRANSCRIBE: &str = "transcribe";
/// 场景标识：整理（录音/文档整理）
pub const APPLIES_SUMMARIZE: &str = "summarize";
/// 场景标识：纪要润色
pub const APPLIES_POLISH: &str = "polish";
/// 场景标识：知识库问答
pub const APPLIES_KB_ASK: &str = "kb_ask";

/// 一个提示词模板（对外 DTO）
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct PromptTemplate {
    pub id: i64,
    pub name: String,
    /// meeting / chat / custom（保留字段，界面用于分组展示）
    pub template_type: String,
    /// 适用场景与特点（列表里名称下方的小字；不是提示词概览）
    pub description: Option<String>,
    /// 用户提示词，含 `{{transcript}}` / `{{context}}` 占位符
    pub prompt: String,
    pub system_prompt: Option<String>,
    pub map_system_prompt: Option<String>,
    pub reduce_system_prompt: Option<String>,
    /// `summarize` / `kb_ask`
    pub applies_to: String,
    pub is_default: bool,
    /// 内置预设：只读，只能克隆后再改（见 [`clone`]）
    pub is_builtin: bool,
    pub created_at: i64,
    pub updated_at: Option<i64>,
}

/// 新建 / 保存模板的入参
#[derive(Debug, Clone, serde::Deserialize)]
pub struct PromptTemplateInput {
    /// None = 新建
    pub id: Option<i64>,
    pub name: String,
    pub template_type: Option<String>,
    pub description: Option<String>,
    pub prompt: String,
    pub system_prompt: Option<String>,
    pub map_system_prompt: Option<String>,
    pub reduce_system_prompt: Option<String>,
    pub applies_to: Option<String>,
    pub is_default: Option<bool>,
}

/// 解析后的可执行提示词：系统提示词已补齐回落
#[derive(Debug, Clone)]
pub struct ResolvedPrompt {
    pub system: String,
    pub map_system: String,
    pub reduce_system: String,
    pub user: String,
}

impl ResolvedPrompt {
    /// 内置兜底：库里一条模板都没有时用（不该发生，但不能没有）
    pub fn builtin(applies_to: &str) -> Self {
        match applies_to {
            APPLIES_KB_ASK => Self {
                system: BUILTIN_KB_SYSTEM.to_string(),
                map_system: BUILTIN_KB_SYSTEM.to_string(),
                reduce_system: BUILTIN_KB_SYSTEM.to_string(),
                user: String::new(),
            },
            APPLIES_TRANSCRIBE => Self {
                system: String::new(),
                map_system: String::new(),
                reduce_system: String::new(),
                user: BUILTIN_TRANSCRIBE_USER.to_string(),
            },
            APPLIES_POLISH => Self {
                system: BUILTIN_POLISH_SYSTEM.to_string(),
                map_system: BUILTIN_POLISH_SYSTEM.to_string(),
                reduce_system: BUILTIN_POLISH_SYSTEM.to_string(),
                user: BUILTIN_POLISH_USER.to_string(),
            },
            _ => Self {
                system: BUILTIN_MEETING_SYSTEM.to_string(),
                map_system: BUILTIN_MEETING_MAP.to_string(),
                reduce_system: BUILTIN_MEETING_REDUCE.to_string(),
                user: BUILTIN_MEETING_USER.to_string(),
            },
        }
    }
}

/// 播种内置模板（幂等，且会把内置预设刷新到当前版本）。
///
/// 迁移只加列不插数据 —— 长文案放 SQL 字符串里既难维护又容易转义出错，
/// 这里用 Rust 常量插。以 `(name, applies_to)` 为键：
/// - 不存在 → 插入（只读内置）；
/// - 已存在且 `is_builtin = 1` → 用最新常量刷新提示词与说明（程序升级能带来改进），
///   用户自建的克隆/自定义模板（`is_builtin = 0`）不受影响；
/// - 已不在预设清单里的内置整理预设 → 删除（用户自建的保留）。
pub fn seed(conn: &Connection) -> Result<()> {
    let now = now_secs();

    let upsert = |name: &str,
                  template_type: &str,
                  scope: &str,
                  prompt: &str,
                  system: &str,
                  map: Option<&str>,
                  reduce: Option<&str>,
                  description: &str|
     -> Result<()> {
        conn.execute(
            "INSERT INTO llm_template
                (name, template_type, prompt, system_prompt, map_system_prompt,
                 reduce_system_prompt, applies_to, is_default, is_builtin, description, created_at)
             SELECT ?1, ?2, ?3, ?4, ?5, ?6, ?7, 0, 1, ?8, ?9
             WHERE NOT EXISTS (
                 SELECT 1 FROM llm_template
                  WHERE name = ?1 AND applies_to = ?7 AND is_builtin = 1
             )",
            params![
                name,
                template_type,
                prompt,
                system,
                map,
                reduce,
                scope,
                description,
                now
            ],
        )?;
        conn.execute(
            "UPDATE llm_template
                SET template_type = ?2, prompt = ?3, system_prompt = ?4,
                    map_system_prompt = ?5, reduce_system_prompt = ?6, description = ?8
              WHERE name = ?1 AND applies_to = ?7 AND is_builtin = 1",
            params![
                name,
                template_type,
                prompt,
                system,
                map,
                reduce,
                scope,
                description
            ],
        )?;
        Ok(())
    };

    // 「文案润色」从整理场景迁入润色场景：内置行原地改 applies_to（保留 id 与用户设置）
    conn.execute(
        "UPDATE llm_template SET applies_to = ?1
          WHERE name = '文案润色' AND is_builtin = 1 AND applies_to = ?2",
        params![APPLIES_POLISH, APPLIES_SUMMARIZE],
    )?;

    upsert(
        "会议纪要",
        "meeting",
        APPLIES_SUMMARIZE,
        BUILTIN_MEETING_USER,
        BUILTIN_MEETING_SYSTEM,
        Some(BUILTIN_MEETING_MAP),
        Some(BUILTIN_MEETING_REDUCE),
        BUILTIN_MEETING_DESC,
    )?;
    for preset in BUILTIN_SCENE_PRESETS {
        upsert(
            preset.name,
            "meeting",
            APPLIES_SUMMARIZE,
            preset.user,
            preset.system,
            Some(preset.map_system),
            Some(preset.reduce_system),
            preset.description,
        )?;
    }
    for preset in BUILTIN_TRANSCRIBE_PRESETS {
        upsert(
            preset.name,
            "custom",
            APPLIES_TRANSCRIBE,
            preset.prompt,
            "",
            None,
            None,
            preset.description,
        )?;
    }
    for preset in BUILTIN_POLISH_PRESETS {
        upsert(
            preset.name,
            "custom",
            APPLIES_POLISH,
            preset.user,
            preset.system,
            None,
            None,
            preset.description,
        )?;
    }
    for preset in BUILTIN_KB_PRESETS {
        upsert(
            preset.name,
            "custom",
            APPLIES_KB_ASK,
            preset.user,
            preset.system,
            None,
            None,
            preset.description,
        )?;
    }

    // 删掉已从预设清单移除的旧内置整理预设（用户自建模板不动）。
    let obsolete: Vec<i64> = {
        let mut stmt = conn.prepare(
            "SELECT id, name FROM llm_template WHERE applies_to = ?1 AND is_builtin = 1",
        )?;
        let rows: Vec<(i64, String)> = stmt
            .query_map(params![APPLIES_SUMMARIZE], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<Result<Vec<_>>>()?;
        rows.into_iter()
            .filter(|(_, name)| {
                name != "会议纪要" && !BUILTIN_SCENE_PRESETS.iter().any(|p| p.name == *name)
            })
            .map(|(id, _)| id)
            .collect()
    };
    for id in obsolete {
        conn.execute("DELETE FROM llm_template WHERE id = ?1", params![id])?;
    }

    // 整理场景的默认预设从「会议纪要」调整为「通用整理」。
    // 只在当前默认仍是内置「会议纪要」时切换；用户自建/自选默认不动。
    {
        let current: Option<(String, bool)> = conn
            .query_row(
                "SELECT name, is_builtin FROM llm_template
                  WHERE applies_to = ?1 AND is_default = 1 LIMIT 1",
                params![APPLIES_SUMMARIZE],
                |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)? != 0)),
            )
            .optional()?;
        if let Some((name, is_builtin)) = current {
            if is_builtin && name == "会议纪要" {
                let target: Option<i64> = conn
                    .query_row(
                        "SELECT id FROM llm_template
                          WHERE applies_to = ?1 AND name = '通用整理' AND is_builtin = 1 LIMIT 1",
                        params![APPLIES_SUMMARIZE],
                        |r| r.get(0),
                    )
                    .optional()?;
                if let Some(id) = target {
                    set_default(conn, id)?;
                }
            }
        }
    }

    // 每个场景必须有且只有一个默认模板；默认被删或首次播种时落到内置主预设。
    for (scope, fallback) in [
        (APPLIES_TRANSCRIBE, "通用转写"),
        (APPLIES_SUMMARIZE, "通用整理"),
        (APPLIES_POLISH, "文案润色"),
        (APPLIES_KB_ASK, "知识库问答"),
    ] {
        let has_default: i64 = conn.query_row(
            "SELECT COUNT(*) FROM llm_template WHERE applies_to = ?1 AND is_default = 1",
            params![scope],
            |r| r.get(0),
        )?;
        if has_default == 0 {
            let id: Option<i64> = conn
                .query_row(
                    "SELECT id FROM llm_template WHERE applies_to = ?1 AND name = ?2 AND is_builtin = 1 LIMIT 1",
                    params![scope, fallback],
                    |r| r.get(0),
                )
                .optional()?;
            if let Some(id) = id {
                set_default(conn, id)?;
            }
        }
    }

    Ok(())
}

/// 列出模板；`applies_to` 为空则返回全部
pub fn list(conn: &Connection, applies_to: Option<&str>) -> Result<Vec<PromptTemplate>> {
    let map_row = |r: &rusqlite::Row<'_>| -> Result<PromptTemplate> {
        Ok(PromptTemplate {
            id: r.get(0)?,
            name: r.get(1)?,
            template_type: r.get(2)?,
            description: r.get(12)?,
            prompt: r.get(3)?,
            system_prompt: r.get(4)?,
            map_system_prompt: r.get(5)?,
            reduce_system_prompt: r.get(6)?,
            applies_to: r.get(7)?,
            is_default: r.get::<_, i64>(8)? == 1,
            is_builtin: r.get::<_, i64>(9)? == 1,
            created_at: r.get(10)?,
            updated_at: r.get(11)?,
        })
    };

    const COLS: &str = "id, name, template_type, prompt, system_prompt, map_system_prompt, \
                        reduce_system_prompt, applies_to, is_default, is_builtin, created_at, \
                        updated_at, description";

    match applies_to {
        Some(scope) => {
            let sql = format!(
                "SELECT {COLS} FROM llm_template WHERE applies_to = ?1 ORDER BY is_default DESC, id"
            );
            let mut stmt = conn.prepare(&sql)?;
            let rows = stmt.query_map(params![scope], map_row)?;
            rows.collect()
        }
        None => {
            let sql =
                format!("SELECT {COLS} FROM llm_template ORDER BY applies_to, is_default DESC, id");
            let mut stmt = conn.prepare(&sql)?;
            let rows = stmt.query_map([], map_row)?;
            rows.collect()
        }
    }
}

/// 校验模板占位符；缺失时返回缺失的占位符名。
///
/// 判定口径与渲染侧一致（[`crate::llm::summarize::has_placeholder`]）：
/// - 整理 / 润色：必须有 `{{transcript}}`，否则模型收不到正文；
/// - 知识库问答：必须有 `{{context}}` 与 `{{question}}`；
/// - 转写：纯文本 initial prompt，不要求占位符。
pub fn missing_placeholder(scope: &str, prompt: &str) -> Option<&'static str> {
    let has = |name| crate::llm::summarize::has_placeholder(prompt, name);
    match scope {
        APPLIES_SUMMARIZE | APPLIES_POLISH => {
            if has("transcript") {
                None
            } else {
                Some("transcript")
            }
        }
        APPLIES_KB_ASK => {
            if !has("context") {
                Some("context")
            } else if !has("question") {
                Some("question")
            } else {
                None
            }
        }
        _ => None,
    }
}

/// 保存模板可能失败的原因。
#[derive(Debug)]
pub enum SaveError {
    /// 数据库写入失败
    Db(rusqlite::Error),
    /// 模板缺少当前场景必需的占位符
    MissingPlaceholder(&'static str),
}

impl From<rusqlite::Error> for SaveError {
    fn from(e: rusqlite::Error) -> Self {
        SaveError::Db(e)
    }
}

impl std::fmt::Display for SaveError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SaveError::Db(e) => write!(f, "{e}"),
            SaveError::MissingPlaceholder(name) => {
                write!(f, "提示词模板缺少 {{{{{name}}}}} 占位符")
            }
        }
    }
}

impl std::error::Error for SaveError {}

impl From<SaveError> for crate::warn::AppError {
    fn from(e: SaveError) -> Self {
        match e {
            SaveError::Db(e) => crate::warn::AppError::from(e.to_string()),
            SaveError::MissingPlaceholder(name) => {
                let placeholder = format!("{{{{{name}}}}}");
                crate::warn::AppError::new(
                    "llmTemplate.missingPlaceholder",
                    format!("提示词模板缺少 {placeholder} 占位符"),
                )
                .param("placeholder", placeholder)
            }
        }
    }
}

/// 新建或更新模板，返回其 id。
///
/// 设为默认时会把同场景其它模板的 `is_default` 清掉 —— 一个场景只能有一个
/// 默认模板，否则 `resolve` 取哪条取决于行序，行为不可预测。
pub fn save(conn: &Connection, input: &PromptTemplateInput) -> std::result::Result<i64, SaveError> {
    let scope = input
        .applies_to
        .clone()
        .unwrap_or_else(|| APPLIES_SUMMARIZE.to_string());
    if let Some(name) = missing_placeholder(&scope, &input.prompt) {
        return Err(SaveError::MissingPlaceholder(name));
    }
    let kind = input
        .template_type
        .clone()
        .unwrap_or_else(|| "custom".to_string());
    let now = now_secs();
    let wants_default = input.is_default.unwrap_or(false);

    // 更新模板内容、默认标记与设置默认必须同事务：否则中途失败会留下
    // 「旧默认已清、新默认没设」或「一个场景两个默认」的半成品状态。
    let tx = conn.unchecked_transaction()?;
    let mut previous_scope: Option<String> = None;
    let id = match input.id {
        Some(id) => {
            let previous: Option<(String, bool)> = tx
                .query_row(
                    "SELECT applies_to, is_default FROM llm_template WHERE id = ?1",
                    params![id],
                    |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)? != 0)),
                )
                .optional()?;
            previous_scope = previous.as_ref().map(|(scope, _)| scope.clone());
            let was_default = previous
                .as_ref()
                .map(|(_, is_default)| *is_default)
                .unwrap_or(false);
            let scope_changed = previous_scope.as_deref().is_some_and(|old| old != scope);
            tx.execute(
                "UPDATE llm_template
                 SET name = ?1, template_type = ?2, prompt = ?3, system_prompt = ?4,
                     map_system_prompt = ?5, reduce_system_prompt = ?6,
                     applies_to = ?7, updated_at = ?8, description = ?10
                 WHERE id = ?9",
                params![
                    input.name,
                    kind,
                    input.prompt,
                    input.system_prompt,
                    input.map_system_prompt,
                    input.reduce_system_prompt,
                    scope.as_str(),
                    now,
                    id,
                    input.description.as_deref().unwrap_or(""),
                ],
            )?;
            if scope_changed && was_default && !wants_default {
                // 默认行改场景但未要求继续默认：不把 is_default=1 带进新场景。
                tx.execute(
                    "UPDATE llm_template SET is_default = 0 WHERE id = ?1",
                    params![id],
                )?;
            }
            id
        }
        None => {
            tx.execute(
                "INSERT INTO llm_template
                    (name, template_type, prompt, system_prompt, map_system_prompt,
                     reduce_system_prompt, applies_to, is_default, created_at, description)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 0, ?8, ?9)",
                params![
                    input.name,
                    kind,
                    input.prompt,
                    input.system_prompt,
                    input.map_system_prompt,
                    input.reduce_system_prompt,
                    scope.as_str(),
                    now,
                    input.description.as_deref().unwrap_or(""),
                ],
            )?;
            tx.last_insert_rowid()
        }
    };

    if wants_default {
        set_default_in(&tx, id)?;
    }
    // 旧场景可能因为默认行被改到别的场景而失去默认，需要补回一个。
    if let Some(old_scope) = previous_scope.as_deref() {
        ensure_scope_default(&tx, old_scope)?;
    }
    ensure_scope_default(&tx, &scope)?;
    tx.commit()?;
    Ok(id)
}

/// 把某模板设为它所属场景的默认
pub fn set_default(conn: &Connection, id: i64) -> Result<()> {
    let tx = conn.unchecked_transaction()?;
    set_default_in(&tx, id)?;
    tx.commit()?;
    Ok(())
}

fn set_default_in(conn: &Connection, id: i64) -> Result<()> {
    let scope: String = conn.query_row(
        "SELECT applies_to FROM llm_template WHERE id = ?1",
        params![id],
        |r| r.get(0),
    )?;
    conn.execute(
        "UPDATE llm_template SET is_default = 0 WHERE applies_to = ?1",
        params![scope],
    )?;
    conn.execute(
        "UPDATE llm_template SET is_default = 1 WHERE id = ?1",
        params![id],
    )?;
    Ok(())
}

/// 保证某场景有且只有一个默认模板（只补缺，不抢已有默认）。
fn ensure_scope_default(conn: &Connection, scope: &str) -> Result<()> {
    let count: i64 = conn.query_row(
        "SELECT COUNT(*) FROM llm_template WHERE applies_to = ?1 AND is_default = 1",
        params![scope],
        |r| r.get(0),
    )?;
    if count > 0 {
        return Ok(());
    }
    let fallback_name = match scope {
        APPLIES_TRANSCRIBE => "通用转写",
        APPLIES_SUMMARIZE => "通用整理",
        APPLIES_POLISH => "文案润色",
        APPLIES_KB_ASK => "知识库问答",
        _ => "",
    };
    let fallback: Option<i64> = if fallback_name.is_empty() {
        None
    } else {
        conn.query_row(
            "SELECT id FROM llm_template
              WHERE applies_to = ?1 AND name = ?2 AND is_builtin = 1 LIMIT 1",
            params![scope, fallback_name],
            |r| r.get(0),
        )
        .optional()?
    };
    let target = match fallback {
        Some(id) => Some(id),
        None => conn
            .query_row(
                "SELECT id FROM llm_template WHERE applies_to = ?1
                  ORDER BY is_builtin DESC, id LIMIT 1",
                params![scope],
                |r| r.get(0),
            )
            .optional()?,
    };
    if let Some(target) = target {
        set_default_in(conn, target)?;
    }
    Ok(())
}

/// 删除模板；默认模板不允许删（删了该场景就没了默认，行为会悄悄变化）
pub fn delete(conn: &Connection, id: i64) -> Result<()> {
    conn.execute(
        "DELETE FROM llm_template WHERE id = ?1 AND is_default = 0",
        params![id],
    )?;
    Ok(())
}

/// 该模板是否为内置预设（只读）。
///
/// 内置模板允许被「使用」（设为默认），但不允许编辑或删除 —— 否则用户
/// 改坏了就再也回不到出厂的提示词。要改就先 [`clone`] 一份。
pub fn is_builtin(conn: &Connection, id: i64) -> Result<bool> {
    let flag: Option<i64> = conn
        .query_row(
            "SELECT is_builtin FROM llm_template WHERE id = ?1",
            params![id],
            |r| r.get(0),
        )
        .optional()?;
    Ok(flag.unwrap_or(0) == 1)
}

/// 克隆一条模板为可编辑副本（内置预设只能这样改）。
///
/// 副本一律 `is_builtin = 0`、`is_default = 0`：克隆完就自动变成默认，会让
/// 「我只是想看看」直接改掉线上行为，所以必须由用户再显式点「设为默认」。
pub fn clone(conn: &Connection, id: i64, name: Option<&str>) -> Result<i64> {
    let now = now_secs();
    let src = conn.query_row(
        "SELECT name, template_type, prompt, system_prompt, map_system_prompt,
                reduce_system_prompt, applies_to, description
         FROM llm_template WHERE id = ?1",
        params![id],
        |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, Option<String>>(3)?,
                r.get::<_, Option<String>>(4)?,
                r.get::<_, Option<String>>(5)?,
                r.get::<_, String>(6)?,
                r.get::<_, Option<String>>(7)?,
            ))
        },
    )?;
    let (src_name, kind, prompt, sys, map, reduce, scope, description) = src;
    let new_name = name
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| format!("{src_name} 副本"));

    conn.execute(
        "INSERT INTO llm_template
            (name, template_type, prompt, system_prompt, map_system_prompt,
             reduce_system_prompt, applies_to, is_default, is_builtin, created_at, description)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 0, 0, ?8, ?9)",
        params![
            new_name,
            kind,
            prompt,
            sys,
            map,
            reduce,
            scope,
            now,
            description
        ],
    )?;
    Ok(conn.last_insert_rowid())
}

/// 库里读出的 `(prompt, system_prompt, map_system_prompt, reduce_system_prompt)`
type PromptRow = (String, Option<String>, Option<String>, Option<String>);

/// 取某场景实际要用的提示词。
///
/// 优先级：指定 `template_id` → 该场景 `is_default` → 内置兜底。
/// 指定 id 不存在时**继续往下找**而不是报错：用户可能删掉了配置里记的模板，
/// 这时候沿用默认模板比让整条录音处理失败合理得多。
pub fn resolve(conn: &Connection, template_id: Option<i64>, applies_to: &str) -> ResolvedPrompt {
    let read_one = |id: i64| -> Option<PromptRow> {
        conn.query_row(
            "SELECT prompt, system_prompt, map_system_prompt, reduce_system_prompt
             FROM llm_template WHERE id = ?1 AND applies_to = ?2",
            params![id, applies_to],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .ok()
    };

    let read_default = || -> Option<PromptRow> {
        conn.query_row(
            "SELECT prompt, system_prompt, map_system_prompt, reduce_system_prompt
             FROM llm_template WHERE applies_to = ?1 AND is_default = 1 LIMIT 1",
            params![applies_to],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .ok()
    };

    let row = template_id.and_then(read_one).or_else(read_default);
    let Some((user, system, map_system, reduce_system)) = row else {
        return ResolvedPrompt::builtin(applies_to);
    };

    let fallback = ResolvedPrompt::builtin(applies_to);
    // 系统提示词留空视为「沿用内置」：用户只改 user prompt 时不该把
    // 系统提示词变成空串（那会让模型完全失去角色约束）。
    let pick = |v: Option<String>, default: &str| -> String {
        match v {
            Some(s) if !s.trim().is_empty() => s,
            _ => default.to_string(),
        }
    };

    // 先解析主系统提示词，再让 map/reduce 回落到**它的结果**而不是原始 Option
    let system_resolved = pick(system.clone(), &fallback.system);

    ResolvedPrompt {
        map_system: pick(map_system, &system_resolved),
        reduce_system: pick(reduce_system, &system_resolved),
        system: system_resolved,
        user,
    }
}

fn now_secs() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mem() -> Connection {
        let conn = Connection::open_in_memory().unwrap();
        crate::db::migrate(&conn).unwrap();
        seed(&conn).unwrap();
        conn
    }

    #[test]
    fn seed_is_idempotent() {
        let conn = mem();
        seed(&conn).unwrap();
        seed(&conn).unwrap();
        let rows = list(&conn, None).unwrap();
        assert_eq!(
            rows.len(),
            19,
            "重复播种不该产生新行（整理 9 + 转写 3 + 润色 4 + 问答 3）"
        );
    }

    #[test]
    fn kb_contract_is_injected_in_front_of_every_style() {
        let concise = compose_kb_system_prompt("只有简洁风格", false);
        assert!(concise.starts_with(KB_ANSWER_CONTRACT));
        assert!(concise.contains(KB_EVIDENCE_STRONG_NOTE));
        assert!(concise.contains("只有简洁风格"));
        let detailed = compose_kb_system_prompt("只有详细风格", true);
        assert!(detailed.starts_with(KB_ANSWER_CONTRACT));
        assert!(detailed.contains(KB_EVIDENCE_WEAK_NOTE));
        assert!(detailed.contains("只有详细风格"));
        assert!(!detailed.contains("只依据片段推理"));
        let no_style = compose_kb_system_prompt("   ", true);
        assert!(no_style.contains(KB_ANSWER_CONTRACT));
        assert!(no_style.contains(KB_EVIDENCE_WEAK_NOTE));
    }

    #[test]
    fn seed_creates_one_default_per_scope() {
        let conn = mem();
        for scope in [
            APPLIES_TRANSCRIBE,
            APPLIES_SUMMARIZE,
            APPLIES_POLISH,
            APPLIES_KB_ASK,
        ] {
            let list = list(&conn, Some(scope)).unwrap();
            assert_eq!(
                list.iter().filter(|t| t.is_default).count(),
                1,
                "{scope} 应恰好一条默认模板"
            );
            assert!(
                list.iter().all(|t| t.is_builtin),
                "{scope} 的模板应全部是内置预设"
            );
        }
        // 整理场景：会议纪要（默认）+ 8 个场景预设（「文案润色」已迁入润色场景）
        let summarize = list(&conn, Some(APPLIES_SUMMARIZE)).unwrap();
        assert_eq!(summarize.len(), 9);
        assert_eq!(summarize[0].name, "通用整理");
        assert!(summarize.iter().any(|t| t.name == "1:1 面谈"));
        assert!(summarize.iter().any(|t| t.name == "团队例会"));
        assert!(summarize.iter().any(|t| t.name == "客户沟通"));
        assert!(summarize.iter().any(|t| t.name == "访谈"));
        assert!(summarize.iter().any(|t| t.name == "讲座/课程"));
        assert!(summarize.iter().any(|t| t.name == "招聘面试"));
        assert!(summarize.iter().any(|t| t.name == "复盘与头脑风暴"));
        assert!(summarize.iter().any(|t| t.name == "通用整理"));
        let transcribe = list(&conn, Some(APPLIES_TRANSCRIBE)).unwrap();
        assert_eq!(transcribe.len(), 3);
        assert!(transcribe.iter().any(|t| t.name == "通用转写"));
        let polish = list(&conn, Some(APPLIES_POLISH)).unwrap();
        assert_eq!(polish.len(), 4);
        assert!(polish.iter().any(|t| t.name == "文案润色"));
        let kb = list(&conn, Some(APPLIES_KB_ASK)).unwrap();
        assert_eq!(kb.len(), 3);
        assert!(kb.iter().any(|t| t.name == "知识库问答"));
        // 每个内置预设都要有「适用场景与特点」说明，不能是空串
        assert!(
            summarize
                .iter()
                .all(|t| t.description.as_deref().unwrap_or("").trim().len() > 10)
        );
    }

    #[test]
    fn default_transcribe_has_no_initial_prompt() {
        let conn = mem();
        let transcribe = list(&conn, Some(APPLIES_TRANSCRIBE)).unwrap();
        let default = transcribe.iter().find(|t| t.is_default).unwrap();
        assert_eq!(default.name, "通用转写");
        assert!(
            default.prompt.is_empty(),
            "默认转写模板不应附加 initial prompt"
        );
        assert_eq!(
            default.description.as_deref(),
            Some(BUILTIN_TRANSCRIBE_DESC)
        );

        // 默认与显式选择默认模板都返回空提示词；pipeline 会把它当作「不传」。
        assert!(ResolvedPrompt::builtin(APPLIES_TRANSCRIBE).user.is_empty());
        assert!(resolve(&conn, None, APPLIES_TRANSCRIBE).user.is_empty());
        assert!(
            resolve(&conn, Some(default.id), APPLIES_TRANSCRIBE)
                .user
                .is_empty()
        );

        // 术语提示仍可作为显式预设使用，不能把其它模板一并清空。
        let others: Vec<_> = transcribe.iter().filter(|t| t.id != default.id).collect();
        assert_eq!(others.len(), 2);
        assert!(others.iter().all(|t| !t.prompt.trim().is_empty()));
    }

    #[test]
    fn seed_clears_stale_builtin_transcribe_prompt_but_keeps_custom_copy() {
        let conn = mem();
        let old_prompt = "以下是录音的逐字转写，请使用规范标点并保留说话人的原话。";
        let builtin_id: i64 = conn
            .query_row(
                "SELECT id FROM llm_template
                  WHERE applies_to = ?1 AND name = '通用转写' AND is_builtin = 1",
                params![APPLIES_TRANSCRIBE],
                |r| r.get(0),
            )
            .unwrap();
        // 模拟旧版本留下的内置行，并制作一份带旧提示词的用户副本。
        conn.execute(
            "UPDATE llm_template SET prompt = ?1, description = '旧说明' WHERE id = ?2",
            params![old_prompt, builtin_id],
        )
        .unwrap();
        let custom_id = clone(&conn, builtin_id, Some("我的旧提示词")).unwrap();
        assert_eq!(
            resolve(&conn, None, APPLIES_TRANSCRIBE).user,
            old_prompt,
            "升级前的默认仍使用旧提示词"
        );

        seed(&conn).unwrap();

        let rows = list(&conn, Some(APPLIES_TRANSCRIBE)).unwrap();
        let builtin = rows.iter().find(|t| t.id == builtin_id).unwrap();
        assert!(builtin.prompt.is_empty(), "内置行应由 seed 刷新为空");
        assert_eq!(
            builtin.description.as_deref(),
            Some(BUILTIN_TRANSCRIBE_DESC)
        );
        assert!(builtin.is_default);
        let custom = rows.iter().find(|t| t.id == custom_id).unwrap();
        assert_eq!(custom.prompt, old_prompt, "用户自定义副本不能被刷新");
        assert!(!custom.is_builtin);
        assert!(!custom.is_default);
        assert!(resolve(&conn, None, APPLIES_TRANSCRIBE).user.is_empty());
    }

    #[test]
    fn resolve_falls_back_to_default_then_builtin() {
        let conn = mem();
        let r = resolve(&conn, None, APPLIES_SUMMARIZE);
        assert!(r.user.contains("{{transcript}}"));
        assert!(!r.system.is_empty());

        // 指定一个不存在的 id：应回落到默认，而不是崩
        let r2 = resolve(&conn, Some(999_999), APPLIES_SUMMARIZE);
        assert!(r2.user.contains("{{transcript}}"));
    }

    #[test]
    fn resolve_rejects_template_from_other_scope() {
        let conn = mem();
        let summarize_id = list(&conn, Some(APPLIES_SUMMARIZE)).unwrap()[0].id;
        // 用整理模板的 id 去解析润色场景：必须回落到润色默认，而不是误用整理提示词
        let r = resolve(&conn, Some(summarize_id), APPLIES_POLISH);
        assert!(r.user.contains("润色"));
        assert!(!r.user.contains("会议纪要"));
        // 转写默认兜底不应带 LLM 占位符
        let t = resolve(&conn, None, APPLIES_TRANSCRIBE);
        assert!(!t.user.contains("{{transcript}}"));
        let p = resolve(&conn, None, APPLIES_POLISH);
        assert!(p.user.contains("{{transcript}}"));
    }

    #[test]
    fn blank_system_prompt_falls_back_to_builtin() {
        let conn = mem();
        let tid = list(&conn, Some(APPLIES_SUMMARIZE)).unwrap()[0].id;
        save(
            &conn,
            &PromptTemplateInput {
                id: Some(tid),
                name: "会议纪要".into(),
                template_type: None,
                description: None,
                prompt: "自定义 {{transcript}}".into(),
                system_prompt: Some("   ".into()),
                map_system_prompt: None,
                reduce_system_prompt: None,
                applies_to: Some(APPLIES_SUMMARIZE.into()),
                is_default: None,
            },
        )
        .unwrap();

        let r = resolve(&conn, None, APPLIES_SUMMARIZE);
        assert_eq!(r.user, "自定义 {{transcript}}");
        assert_eq!(r.system, BUILTIN_MEETING_SYSTEM, "空白系统提示应回落");
        // map/reduce 留空时回落到**已解析的主系统提示词**，而不是各自的
        // 内置常量 —— 用户改主提示词时期望分块阶段也跟着变
        assert_eq!(r.map_system, BUILTIN_MEETING_SYSTEM);
    }

    #[test]
    fn only_one_default_per_scope() {
        let conn = mem();
        let second = save(
            &conn,
            &PromptTemplateInput {
                id: None,
                name: "备选".into(),
                template_type: None,
                description: None,
                prompt: "x {{transcript}}".into(),
                system_prompt: None,
                map_system_prompt: None,
                reduce_system_prompt: None,
                applies_to: Some(APPLIES_SUMMARIZE.into()),
                is_default: Some(true),
            },
        )
        .unwrap();

        let rows = list(&conn, Some(APPLIES_SUMMARIZE)).unwrap();
        let defaults: Vec<_> = rows.iter().filter(|t| t.is_default).collect();
        assert_eq!(defaults.len(), 1, "同场景只能有一个默认模板");
        assert_eq!(defaults[0].id, second);
    }

    #[test]
    fn default_template_cannot_be_deleted() {
        let conn = mem();
        let tid = list(&conn, Some(APPLIES_SUMMARIZE)).unwrap()[0].id;
        delete(&conn, tid).unwrap();
        assert_eq!(
            list(&conn, Some(APPLIES_SUMMARIZE)).unwrap().len(),
            9,
            "默认模板不该被删除"
        );
    }

    #[test]
    fn summarize_default_moves_from_meeting_to_general() {
        let conn = mem();
        let meeting_id = list(&conn, Some(APPLIES_SUMMARIZE))
            .unwrap()
            .into_iter()
            .find(|t| t.name == "会议纪要")
            .unwrap()
            .id;
        set_default(&conn, meeting_id).unwrap();
        assert_eq!(
            list(&conn, Some(APPLIES_SUMMARIZE)).unwrap()[0].name,
            "会议纪要"
        );
        seed(&conn).unwrap();
        assert_eq!(
            list(&conn, Some(APPLIES_SUMMARIZE)).unwrap()[0].name,
            "通用整理"
        );
    }

    #[test]
    fn seed_keeps_user_chosen_default() {
        let conn = mem();
        save(
            &conn,
            &PromptTemplateInput {
                id: None,
                name: "我的整理".into(),
                template_type: None,
                description: None,
                prompt: "{{transcript}}".into(),
                system_prompt: None,
                map_system_prompt: None,
                reduce_system_prompt: None,
                applies_to: Some(APPLIES_SUMMARIZE.into()),
                is_default: Some(true),
            },
        )
        .unwrap();
        seed(&conn).unwrap();
        assert_eq!(
            list(&conn, Some(APPLIES_SUMMARIZE)).unwrap()[0].name,
            "我的整理"
        );
    }

    fn custom_template(scope: &str, prompt: &str) -> PromptTemplateInput {
        PromptTemplateInput {
            id: None,
            name: "测试模板".into(),
            template_type: None,
            description: None,
            prompt: prompt.into(),
            system_prompt: None,
            map_system_prompt: None,
            reduce_system_prompt: None,
            applies_to: Some(scope.into()),
            is_default: None,
        }
    }

    #[test]
    fn save_rejects_summarize_template_without_transcript_placeholder() {
        let conn = mem();
        let before = list(&conn, Some(APPLIES_SUMMARIZE)).unwrap().len();
        let err = save(
            &conn,
            &custom_template(APPLIES_SUMMARIZE, "请整理成会议纪要"),
        )
        .unwrap_err();
        assert!(
            err.to_string().contains("transcript"),
            "错误应指明缺少的占位符: {err}"
        );
        assert_eq!(
            list(&conn, Some(APPLIES_SUMMARIZE)).unwrap().len(),
            before,
            "被拒绝的保存不得插入新行"
        );
    }

    #[test]
    fn save_rejects_update_that_drops_transcript_placeholder() {
        let conn = mem();
        let tid = list(&conn, Some(APPLIES_SUMMARIZE)).unwrap()[0].id;
        let original = list(&conn, Some(APPLIES_SUMMARIZE)).unwrap()[0]
            .prompt
            .clone();
        let mut input = custom_template(APPLIES_SUMMARIZE, "请只输出议程");
        input.id = Some(tid);
        let err = save(&conn, &input).unwrap_err();
        assert!(err.to_string().contains("transcript"), "{err}");
        let after = list(&conn, Some(APPLIES_SUMMARIZE)).unwrap();
        assert_eq!(after[0].prompt, original, "被拒绝的更新不得改动原模板");
    }

    #[test]
    fn save_accepts_spaced_transcript_placeholders_for_summarize_and_polish() {
        let conn = mem();
        for scope in [APPLIES_SUMMARIZE, APPLIES_POLISH] {
            for prompt in [
                "{{transcript}}",
                "{{ transcript }}",
                "{{transcript }}",
                "{{ transcript}}",
            ] {
                save(&conn, &custom_template(scope, prompt))
                    .unwrap_or_else(|e| panic!("{scope} {prompt:?} 应通过校验: {e}"));
            }
        }
    }

    #[test]
    fn save_accepts_transcript_after_unclosed_placeholder_prefix() {
        let conn = mem();
        save(
            &conn,
            &custom_template(APPLIES_SUMMARIZE, "前缀 {{未闭合 {{transcript}}"),
        )
        .expect("未闭合的 {{ 前缀不应让后面的合法 {{transcript}} 被漏判");
    }

    fn defaults_in(conn: &Connection, scope: &str) -> Vec<i64> {
        let mut stmt = conn
            .prepare(
                "SELECT id FROM llm_template
                  WHERE applies_to = ?1 AND is_default = 1 ORDER BY id",
            )
            .unwrap();
        let rows = stmt
            .query_map(params![scope], |r| r.get::<_, i64>(0))
            .unwrap();
        rows.map(|r| r.unwrap()).collect()
    }

    #[test]
    fn save_moving_default_template_keeps_one_default_per_scope() {
        let conn = mem();
        let mut input = custom_template(APPLIES_SUMMARIZE, "{{transcript}}");
        input.name = "可迁移模板".into();
        input.is_default = Some(true);
        let id = save(&conn, &input).unwrap();
        assert_eq!(defaults_in(&conn, APPLIES_SUMMARIZE), vec![id]);
        input.id = Some(id);

        // 迁移到润色场景但不显式设默认：新场景保留原有默认，迁移行不得带着
        // is_default=1 过去制造两个默认；旧场景要补回一个默认。
        input.applies_to = Some(APPLIES_POLISH.into());
        input.is_default = None;
        save(&conn, &input).unwrap();
        let summarize_defaults = defaults_in(&conn, APPLIES_SUMMARIZE);
        assert_eq!(summarize_defaults.len(), 1, "旧场景必须仍有且只有一个默认");
        assert_ne!(summarize_defaults[0], id);
        let polish_defaults = defaults_in(&conn, APPLIES_POLISH);
        assert_eq!(polish_defaults.len(), 1, "新场景不能出现两个默认");
        assert_ne!(polish_defaults[0], id, "未显式设默认的迁移行应清掉默认标记");

        // 从非默认行迁回并显式设默认：新场景只留它，旧场景仍补回默认。
        input.applies_to = Some(APPLIES_SUMMARIZE.into());
        input.is_default = Some(true);
        save(&conn, &input).unwrap();
        assert_eq!(defaults_in(&conn, APPLIES_SUMMARIZE), vec![id]);
        let polish_defaults = defaults_in(&conn, APPLIES_POLISH);
        assert_eq!(polish_defaults.len(), 1);
        assert_ne!(polish_defaults[0], id);

        // 默认行再次换场景且仍要求默认：旧场景补默认，新场景只留它一个。
        input.applies_to = Some(APPLIES_POLISH.into());
        input.is_default = Some(true);
        save(&conn, &input).unwrap();
        assert_eq!(defaults_in(&conn, APPLIES_POLISH), vec![id]);
        assert_eq!(defaults_in(&conn, APPLIES_SUMMARIZE).len(), 1);
        for scope in [
            APPLIES_TRANSCRIBE,
            APPLIES_SUMMARIZE,
            APPLIES_POLISH,
            APPLIES_KB_ASK,
        ] {
            assert_eq!(
                defaults_in(&conn, scope).len(),
                1,
                "场景 {scope} 应恰有一个默认"
            );
        }
    }

    #[test]
    fn save_validates_kb_ask_but_not_transcribe_placeholders() {
        let conn = mem();
        let err = save(&conn, &custom_template(APPLIES_KB_ASK, "{{question}}")).unwrap_err();
        assert!(err.to_string().contains("context"), "{err}");
        let err = save(&conn, &custom_template(APPLIES_KB_ASK, "{{context}}")).unwrap_err();
        assert!(err.to_string().contains("question"), "{err}");
        save(
            &conn,
            &custom_template(APPLIES_KB_ASK, "{{ context }}\n{{ question }}"),
        )
        .unwrap();

        // 转写是纯文本 initial prompt，没有占位符也应允许保存。
        save(&conn, &custom_template(APPLIES_TRANSCRIBE, "术语：声屉")).unwrap();
        save(&conn, &custom_template(APPLIES_TRANSCRIBE, "")).unwrap();
    }
}
