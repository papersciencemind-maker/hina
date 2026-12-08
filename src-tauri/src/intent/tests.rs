use super::*;
use chrono::{NaiveDate, NaiveDateTime, TimeZone};

/// Tuesday 8 December 2026, 10:00.
fn now() -> NaiveDateTime {
    NaiveDate::from_ymd_opt(2026, 12, 8).unwrap().and_hms_opt(10, 0, 0).unwrap()
}

fn read(text: &str) -> (String, String, Option<String>, Option<u32>) {
    let norm = normalize(text);
    let w = when::parse(&norm, text, now());
    let t = title(text, &norm, &w.spans);
    (t, w.date.format("%m-%d").to_string(), w.time.map(|t| t.format("%H:%M").to_string()), w.minutes)
}

#[test]
fn normalize_keeps_positions() {
    let s = "Nhắc tôi ĐI chợ lúc 3h";
    assert_eq!(normalize(s), "nhac toi di cho luc 3h");
    assert_eq!(normalize(s).chars().count(), s.chars().count());
}

/// Message, title, date (MM-DD), time, minutes.
type Case<'a> = (&'a str, &'a str, &'a str, Option<String>, Option<u32>);

#[test]
fn reads_dates_times_and_titles() {
    let t = |s: &str| Some(s.to_string());
    let cases: &[Case] = &[
        ("nhắc tôi họp nhóm lúc 3h chiều mai", "Họp nhóm", "12-09", t("15:00"), None),
        ("nhac toi mai 3h hop nhom", "Hop nhom", "12-09", t("15:00"), None),
        ("8h tối nay gọi cho mẹ nhé", "Gọi cho mẹ", "12-08", t("20:00"), None),
        ("thứ 6 đi khám răng", "Đi khám răng", "12-11", None, None),
        ("thứ hai tuần sau nộp báo cáo", "Nộp báo cáo", "12-14", None, None),
        ("30 phút nữa uống thuốc", "Uống thuốc", "12-08", t("10:30"), None),
        ("họp lúc 14:30 trong 45 phút", "Họp", "12-08", t("14:30"), Some(45)),
        ("remind me to call mom at 7pm tomorrow", "Call mom", "12-09", t("19:00"), None),
        ("dentist on friday at 9am", "Dentist", "12-11", t("09:00"), None),
        ("nộp hồ sơ trước 17h ngày 15/12", "Nộp hồ sơ", "12-15", t("17:00"), None),
        ("chụp ảnh cưới chủ nhật 7 giờ rưỡi sáng", "Chụp ảnh cưới", "12-13", t("07:30"), None),
        ("cuối tuần dọn nhà", "Dọn nhà", "12-12", None, None),
        ("chủ nhật dọn nhà nhé", "Dọn nhà", "12-13", None, None),
        ("tôi cần mua sữa", "Mua sữa", "12-08", None, None),
        ("Hina ơi nhắc tôi đi chợ nha", "Đi chợ", "12-08", None, None),
        ("ngày mốt đóng tiền điện", "Đóng tiền điện", "12-10", None, None),
        ("in 2 hours send the invoice", "Send the invoice", "12-08", t("12:00"), None),
        ("chạy bộ 6h sáng mai 1 tiếng", "Chạy bộ", "12-09", t("06:00"), Some(60)),
        ("tối thứ 6 ăn tối với bạn", "Ăn tối với bạn", "12-11", None, None),
        ("họp phụ huynh 7h tối thứ 7", "Họp phụ huynh", "12-12", t("19:00"), None),
        ("ngày 20 trả sách thư viện", "Trả sách thư viện", "12-20", None, None),
        ("ngày 5 đóng tiền nhà", "Đóng tiền nhà", "01-05", None, None),
        ("3h họp", "Họp", "12-08", t("15:00"), None),
        ("pay rent on Jan 1st", "Pay rent", "01-01", None, None),
        ("nhắc tôi 9h tối gọi lại cho chị Hoa", "Gọi lại cho chị Hoa", "12-08", t("21:00"), None),
        // more ways to say it
        ("hãy nhắc tôi gọi thợ sửa điện lúc 7h45 sáng mai", "Gọi thợ sửa điện", "12-09", t("07:45"), None),
        ("đặt nhắc nhở nộp thuế cuối tháng", "Nộp thuế", "12-31", None, None),
        ("tháng sau gia hạn bảo hiểm", "Gia hạn bảo hiểm", "01-01", None, None),
        ("3 ngày nữa về quê", "Về quê", "12-11", None, None),
        ("8 giờ kém 15 sáng mai coi thi", "Coi thi", "12-09", t("07:45"), None),
        ("can you remind me to call the plumber at half past 3", "Call the plumber", "12-08", t("15:30"), None),
        ("make sure I pay the taxes next tuesday at 4pm", "Pay the taxes", "12-15", t("16:00"), None),
        ("yoga class at 6 o'clock tomorrow", "Yoga class", "12-09", t("18:00"), None),
        // found in review
        ("họp lúc 3 giờ 15 phút", "Họp", "12-08", t("15:15"), None),
        ("8 giờ kém 15 phút sáng mai coi thi", "Coi thi", "12-09", t("07:45"), None),
        ("khoảng 3h chiều gọi khách", "Gọi khách", "12-08", t("15:00"), None),
        ("tầm 9h tối gọi mẹ", "Gọi mẹ", "12-08", t("21:00"), None),
        ("sau 5h chiều đi chợ", "Đi chợ", "12-08", t("17:00"), None),
        ("gọi cho Mai lúc 3h", "Gọi cho Mai", "12-08", t("15:00"), None),
        ("mai gọi cho Mai", "Gọi cho Mai", "12-09", None, None),
        ("họp nhóm 3-4 người lúc 9h", "Họp nhóm 3-4 người", "12-08", t("21:00"), None),
        ("12h đêm nay backup máy", "Backup máy", "12-09", t("00:00"), None),
        ("họp lúc 2h 45 phút", "Họp", "12-08", t("14:45"), None),
        ("khoảng 2 tiếng nữa gọi lại", "Gọi lại", "12-08", t("12:00"), None),
        // Chinese
        ("明天下午3点提醒我开会", "开会", "12-09", t("15:00"), None),
        ("提醒我明天下午三点去银行", "去银行", "12-09", t("15:00"), None),
        ("今晚8点给妈妈打电话", "给妈妈打电话", "12-08", t("20:00"), None),
        ("下周一交报告", "交报告", "12-14", None, None),
        ("30分钟后吃药", "吃药", "12-08", t("10:30"), None),
        ("周五晚上7点和朋友吃饭", "和朋友吃饭", "12-11", t("19:00"), None),
        ("12月20号交房租", "交房租", "12-20", None, None),
        ("明天上午10点半面试，大概1个小时", "面试", "12-09", t("10:30"), Some(60)),
        // Japanese
        ("明日の15時に会議をリマインドして", "会議", "12-09", t("15:00"), None),
        ("金曜日に歯医者", "歯医者", "12-11", None, None),
        ("来週の月曜日にレポートを提出する", "レポートを提出する", "12-14", None, None),
        ("2時間後に薬を飲む", "薬を飲む", "12-08", t("12:00"), None),
        ("今夜8時に母に電話する", "母に電話する", "12-08", t("20:00"), None),
        ("12月15日に家賃を払う", "家賃を払う", "12-15", None, None),
        ("明日の午後2時半に面接があります", "面接", "12-09", t("14:30"), None),
        ("明日の朝9時にジムに行く、1時間", "ジムに行く", "12-09", t("09:00"), Some(60)),
    ];
    let mut bad = Vec::new();
    for (text, title_, date, time, minutes) in cases {
        let got = read(text);
        let want = (title_.to_string(), date.to_string(), time.clone(), *minutes);
        if got != want {
            bad.push(format!("{text:?}\n   got  {got:?}\n   want {want:?}"));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

#[test]
fn look_alike_words_are_not_dates() {
    for s in ["mãi mãi bên nhau", "tôi ăn một cái bánh", "cái này đẹp quá", "nhắc tôi gọi cho Thu", "tôi thu tiền nhà"] {
        let w = when::parse(&normalize(s), s, now());
        assert!(!w.found, "{s:?} read as {w:?}");
    }
}

/// Sentences written by hand, not from the generator's templates.
#[test]
fn classifier_on_new_sentences() {
    use Intent::*;
    let cases: &[(Intent, &str)] = &[
        (Add, "chiều nay 4h họp hội đồng"),
        (Add, "mai nhớ mang áo mưa"),
        (Add, "thứ 5 tuần sau thi học kỳ"),
        (Add, "nhắc em 9h tối gọi lại cho chị Hoa"),
        (Add, "tối mai đi xem phim với Lan"),
        (Add, "pay rent on the 1st"),
        (Add, "remind me to stretch in 1 hour"),
        (Add, "8h sáng mai chụp ảnh kỷ yếu"),
        (Add, "cần in đề kiểm tra cho lớp 11 trước thứ 4"),
        (Add, "meeting with the principal tomorrow at 2"),
        (Add, "nhac toi 5h chieu don con"),
        (Add, "mai hop phu huynh luc 7h"),
        (Add, "thứ 7 này đi đám cưới bạn Tuấn"),
        (Add, "nhớ gửi ảnh cho khách trước thứ 6"),
        (List, "mai có gì không Hina"),
        (List, "tuần này tôi có những việc gì"),
        (List, "what have I got on thursday"),
        (List, "còn việc nào chưa xong không"),
        (List, "xem lịch giúp mình với"),
        (List, "hom nay co viec gi"),
        (Done, "mình đón con rồi"),
        (Done, "xong vụ in đề rồi nhé"),
        (Done, "đã nộp báo cáo"),
        (Done, "I already called mom"),
        (Done, "finished the slides"),
        (Done, "da goi cho me roi"),
        (Other, "trời hôm nay lạnh ghê"),
        (Other, "bạn có thích mèo không"),
        (Other, "viết giúp mình đoạn giới thiệu bản thân"),
        (Other, "giá xăng hôm nay bao nhiêu"),
        (Other, "what's 3 times 7"),
        (Other, "translate good morning to Japanese"),
        (Other, "chán quá đi"),
        (Other, "Hina ơi kể chuyện đi"),
        (Other, "tìm cho tôi file ảnh hôm qua"),
        (Other, "tóm tắt giúp tôi bài báo này"),
        (Other, "bạn nghĩ sao về chiếc máy ảnh này"),
        // Chinese
        (Add, "后天上午去体检"),
        (Add, "提醒我晚上九点给老师回邮件"),
        (Add, "下周三交论文"),
        (List, "明天有什么事吗"),
        (List, "这周还有哪些任务"),
        (Done, "论文写完了"),
        (Done, "我已经交了房租"),
        (Other, "今天好冷啊"),
        (Other, "帮我翻译一下这句话"),
        (Other, "你喜欢猫吗"),
        // Japanese
        (Add, "明後日の朝に病院に行く"),
        (Add, "夜9時に先生にメールを送るのをリマインドして"),
        (Add, "来週の水曜日に論文を出す"),
        (List, "明日は何か予定ある"),
        (List, "今週のやることを見せて"),
        (Done, "論文書き終わった"),
        (Done, "もう家賃払ったよ"),
        (Other, "今日はすごく寒い"),
        (Other, "この文を翻訳して"),
        (Other, "猫は好き"),
    ];
    let mut wrong = Vec::new();
    for (want, s) in cases {
        let (got, p) = classify(s);
        // A task is only proposed above the threshold.
        let got = if got == Add && p < ADD_THRESHOLD { Other } else { got };
        if got != *want {
            wrong.push(format!("{s:?}: {got:?} ({p:.2}), want {want:?}"));
        }
    }
    let acc = 1.0 - wrong.len() as f32 / cases.len() as f32;
    println!("accuracy {acc:.2}\n{}", wrong.join("\n"));
    assert!(acc >= 0.85, "accuracy {acc:.2}:\n{}", wrong.join("\n"));
    // Proposing a task for plain chat is the worst mistake.
    let false_adds: Vec<_> = wrong.iter().filter(|w| w.contains(": Add")).collect();
    assert!(false_adds.len() <= 1, "{false_adds:?}");
}

#[test]
fn detect_builds_the_task() {
    let now = Local.from_local_datetime(&now()).unwrap();
    let d = detect("nhắc tôi nộp báo cáo lúc 4h chiều mai nhé", now);
    assert_eq!(d.intent, Intent::Add);
    let t = d.task.unwrap();
    assert_eq!((t.title.as_str(), t.date.as_str(), t.time.as_deref()), ("Nộp báo cáo", "2026-12-09", Some("16:00")));
    assert!(detect("bạn khỏe không", now).task.is_none());
}

#[test]
fn training_is_quick() {
    let t = std::time::Instant::now();
    let _ = classify("warm up");
    // Debug builds are much slower than release; this only guards against a big slip.
    assert!(t.elapsed().as_secs() < 20, "{:?}", t.elapsed());
}

