#!/usr/bin/env python3
"""Make the training sentences for Hina's built-in task detector.

Writes src-tauri/src/intent/intents.tsv (label<TAB>sentence). Labels:
  add   - the user mentions something to do / remember / attend
  list  - the user asks what is planned
  done  - the user says a task is finished
  other - anything else (chat, questions, requests for files, web, writing...)

The detector strips accents before reading, so sentences are written with accents and an
unaccented copy is not needed. Run from the repo root: python3 scripts/gen_intents.py
"""

import random
from pathlib import Path

random.seed(7)
OUT = Path(__file__).resolve().parent.parent / "src-tauri/src/intent/intents.tsv"

# ---------- pieces ----------

VI_ACTIVITIES = [
    "họp nhóm", "họp với sếp", "nộp báo cáo", "gọi cho mẹ", "gọi điện cho khách hàng", "đi khám răng",
    "uống thuốc", "đi chợ", "mua sữa", "mua quà sinh nhật", "đóng tiền điện", "đóng tiền nhà", "trả sách thư viện",
    "chấm bài", "soạn giáo án", "dạy lớp 10A", "dạy thêm", "họp phụ huynh", "đón con", "đưa con đi học",
    "tập thể dục", "chạy bộ", "đi bơi", "học tiếng Anh", "ôn thi", "làm bài tập", "viết báo cáo", "gửi email cho thầy",
    "gửi file cho chị Lan", "sửa slide", "in tài liệu", "photo đề thi", "đi ngân hàng", "rút tiền", "đổ xăng",
    "rửa xe", "dọn nhà", "giặt đồ", "nấu cơm", "đi siêu thị", "đặt vé máy bay", "gia hạn hợp đồng", "phỏng vấn",
    "ăn tối với bạn", "đi đám cưới", "đi sinh nhật Minh", "chụp ảnh cưới", "giao ảnh cho khách", "chỉnh ảnh",
    "backup máy tính", "cập nhật phần mềm", "tưới cây", "cho mèo ăn", "đi tiêm phòng", "khám sức khỏe",
    "nộp hồ sơ", "ký hợp đồng", "chuẩn bị bài thuyết trình", "đọc tài liệu", "học bài", "viết blog",
    "thanh toán thẻ tín dụng", "gặp khách", "đi cắt tóc", "lấy đồ giặt", "sạc pin máy ảnh", "trả lời tin nhắn của Hùng",
    "kiểm tra email", "đi làm thủ tục", "ra sân bay", "đón bạn ở sân bay", "họp online", "học lái xe",
    "họp hội đồng", "họp tổ chuyên môn", "coi thi", "chấm thi", "nhập điểm", "lên lớp", "dự giờ", "sinh hoạt lớp",
    "nộp đề cương", "gặp phụ huynh em An", "trả bài kiểm tra", "đi chụp kỷ yếu", "chụp ảnh sản phẩm", "in ảnh",
    "đi khám mắt", "lấy thuốc", "đóng học phí cho con", "đi họp lớp", "về quê", "mua vé xe", "sửa máy giặt",
    "gọi thợ sửa điện", "nạp tiền điện thoại", "gia hạn bảo hiểm", "đổi dầu xe", "đi đăng kiểm", "đi chùa",
    "thăm ông bà", "mua hoa", "gửi hàng", "nhận hàng", "trả tiền cho Nam", "chuyển khoản tiền nhà", "nộp thuế",
]
EN_ACTIVITIES = [
    "call mom", "team meeting", "submit the report", "dentist appointment", "take my medicine", "buy milk",
    "pay the electricity bill", "pick up the kids", "go to the gym", "go running", "study English", "finish the slides",
    "send the invoice", "email the client", "grade the tests", "prepare the lesson plan", "book flight tickets",
    "renew my passport", "clean the house", "do the laundry", "water the plants", "feed the cat", "meet John",
    "lunch with Sarah", "job interview", "doctor appointment", "back up my laptop", "update the website",
    "return the library books", "go to the bank", "car service", "pick up the dry cleaning", "write the blog post",
    "edit the photos", "deliver photos to the client", "charge the camera batteries", "parent teacher meeting",
    "staff meeting", "mark the exams", "enter the grades", "pick up my prescription", "visit grandma", "buy flowers",
    "ship the package", "renew the insurance", "oil change", "haircut", "pay the taxes", "call the plumber",
    "practice piano", "yoga class", "submit the assignment", "review the contract", "print the handouts",
]

VI_TIMES = [
    "lúc 3h chiều", "3h chiều mai", "lúc 9 giờ sáng", "8h tối nay", "tối nay", "sáng mai", "chiều mai", "ngày mai",
    "mai", "thứ 6", "thứ hai tuần sau", "chủ nhật", "cuối tuần", "15/12", "ngày 20", "lúc 14:30", "10h30 sáng mai",
    "2 tiếng nữa", "30 phút nữa", "trưa nay", "trước 5h chiều", "tuần sau", "thứ 7 này", "ngày mốt", "7 giờ rưỡi tối",
    "sáng thứ 2", "chiều thứ 5", "lúc 6h sáng", "1 tiếng nữa", "ngày 1/1", "tối thứ 6", "9h", "lúc 16h", "đầu tuần sau",
    "tháng sau", "cuối tháng", "sáng nay", "12h trưa", "nửa đêm nay", "3 ngày nữa", "sau 2 ngày", "8 giờ kém 15",
    "trưa mai", "tối mai", "chiều chủ nhật", "t2 tuần sau", "thứ ba", "thứ tư tuần tới", "ngày 25 tháng 12", "lúc 7h45",
]
EN_TIMES = [
    "at 3pm", "tomorrow at 9", "tonight", "tomorrow morning", "on friday", "next monday", "this weekend", "at 10:30",
    "in 2 hours", "in 30 minutes", "on Dec 15", "by 5pm", "this afternoon", "next week", "on sunday at 8am",
    "tomorrow", "today at noon", "at 7 tonight", "on the 20th", "this evening",
    "next month", "at half past 3", "at 5 o'clock", "in 3 days", "on wednesday morning", "next tuesday at 4pm",
    "at midnight", "the day after tomorrow", "end of the month", "this saturday",
]

VI_ADD_FRAMES = [
    "nhắc tôi {a} {t}", "nhắc mình {a} {t}", "nhắc em {a} {t} nhé", "Hina ơi nhắc tôi {a} {t}", "nhớ nhắc tôi {a} {t}",
    "{t} tôi phải {a}", "{t} mình cần {a}", "tôi cần {a} {t}", "mình phải {a} {t}", "{a} {t}", "{t} {a}",
    "thêm task {a} {t}", "thêm việc {a} {t}", "ghi lại giúp tôi: {a} {t}", "lên lịch {a} {t}", "đặt lịch {a} {t}",
    "{t} có {a}", "{t} có lịch {a}", "đừng để tôi quên {a} {t}", "nhớ {a} {t} nha", "{a} vào {t}", "tạo task {a} {t}",
    "ghi chú: {t} {a}", "{t} em phải {a}", "{t} anh có hẹn {a}", "deadline {a} là {t}", "{a} hạn chót {t}",
    "nhắc mình {t} {a} với", "tôi sẽ {a} {t}, nhắc tôi nhé", "lịch: {a} {t}",
    "hãy nhắc tôi {a} {t}", "nhắc nhở tôi {a} {t}", "đặt nhắc nhở {a} {t}", "nhớ giùm tôi {t} {a}", "{t} nhớ {a} nha",
    "{t} mình định {a}", "{t} tôi muốn {a}, nhắc tôi", "note lại: {a} {t}", "{t} có hẹn {a}", "hẹn {a} {t}",
    "lên kế hoạch {a} {t}", "{t} phải nhớ {a}", "{a} trước {t}", "{t} nhắc em {a} nhé", "sắp xếp lịch {a} {t}",
]
VI_ADD_NOTIME = [
    "nhắc tôi {a}", "tôi cần {a}", "nhớ {a}", "thêm việc {a}", "thêm vào danh sách việc: {a}", "ghi lại: {a}",
    "mình phải {a}", "việc cần làm: {a}", "todo: {a}", "đừng quên {a}", "nhắc mình {a} nha", "tạo task {a}",
]
EN_ADD_FRAMES = [
    "remind me to {a} {t}", "remind me {t} to {a}", "{a} {t}", "{t} {a}", "I need to {a} {t}", "I have to {a} {t}",
    "add a task: {a} {t}", "add {a} {t} to my list", "schedule {a} {t}", "don't forget to {a} {t}",
    "set a reminder to {a} {t}", "put {a} on my calendar {t}", "I've got {a} {t}", "{a} is due {t}",
    "Hina, remind me to {a} {t}", "please remind me to {a} {t}", "todo: {a} {t}",
    "can you remind me to {a} {t}", "make sure I {a} {t}", "I'm going to {a} {t}", "I plan to {a} {t}",
    "remember to {a} {t}", "gotta {a} {t}", "there's a {a} {t}", "I have a {a} {t}", "{t} I need to {a}",
]
EN_ADD_NOTIME = ["remind me to {a}", "I need to {a}", "add task {a}", "todo: {a}", "don't let me forget to {a}", "add {a} to my tasks"]

VI_LIST = [
    "hôm nay tôi có việc gì", "hôm nay có lịch gì không", "mai tôi có việc gì", "lịch ngày mai thế nào",
    "tuần này có gì", "xem lịch hôm nay", "danh sách việc hôm nay", "còn việc gì chưa làm", "tôi còn task nào",
    "liệt kê task", "thứ 6 tôi bận gì", "chiều nay có họp không", "hôm nay phải làm gì", "những việc còn lại",
    "kế hoạch hôm nay", "việc nào sắp tới", "có deadline nào không", "cho xem lịch tuần sau", "mai mấy giờ họp",
    "nhắc lại lịch hôm nay", "còn bao nhiêu việc", "tôi có quên việc gì không", "các task quá hạn", "lịch cuối tuần",
    "hôm nay có gì cần làm không Hina", "mai có lịch gì nhỉ", "việc hôm nay", "danh sách task", "những gì phải làm tuần này",
    "check lịch giúp tôi", "xem giúp mình hôm nay có gì", "sáng mai có việc gì", "tối nay có hẹn gì không",
    "còn gì chưa xong", "những việc chưa xong", "việc nào chưa hoàn thành", "có việc gì chưa làm xong không",
    "còn bao nhiêu việc chưa xong", "xem lịch giúp tôi", "cho mình xem lịch", "mở lịch cho tôi xem", "xem lịch đi",
    "lịch của tôi", "xem danh sách việc giúp mình",
]
EN_LIST = [
    "what do I have today", "what's on my schedule tomorrow", "show my tasks", "list my tasks", "any meetings today",
    "what's left to do", "what's next", "do I have anything this weekend", "what's my plan for today", "show today's agenda",
    "anything due this week", "what tasks are overdue", "what do I need to do today", "my to-do list", "am I free tomorrow afternoon",
    "what's on the calendar", "read me my tasks", "what's planned for friday",
]

VI_DONE = [
    "xong {a} rồi", "mình {a} xong rồi", "đã {a}", "tôi đã {a} rồi", "{a} xong rồi nhé", "đánh dấu xong {a}",
    "hoàn thành {a}", "{a} xong", "xong việc {a}", "đã làm xong {a}", "check {a} xong rồi", "{a} done rồi",
    "em {a} rồi", "mình vừa {a} xong", "xong rồi, {a}", "gạch {a} đi", "{a} hoàn thành rồi",
]
EN_DONE = [
    "done with {a}", "I finished {a}", "I did {a}", "{a} is done", "mark {a} as done", "check off {a}", "finished {a}",
    "completed {a}", "just did {a}", "{a} done", "tick off {a}",
]

VI_OTHER = [
    "chào Hina", "Hina ơi", "bạn khỏe không", "hôm nay trời đẹp quá", "trời mưa to quá", "mệt quá", "buồn ngủ ghê",
    "kể chuyện cười đi", "bạn tên gì", "bạn làm được gì", "cảm ơn nhé", "ok", "ừ", "hihi", "dễ thương quá",
    "tóm tắt file này giúp tôi", "dịch đoạn này sang tiếng Anh", "viết giúp tôi một email xin nghỉ phép",
    "sửa lỗi chính tả đoạn văn này", "giải thích định luật Ohm", "tìm trên mạng giá vàng hôm nay", "thời tiết ngày mai thế nào",
    "mai là thứ mấy", "bây giờ là mấy giờ", "mấy giờ rồi", "hôm nay ngày bao nhiêu", "còn bao nhiêu ngày nữa đến Tết",
    "3h sáng rồi mà chưa ngủ được", "hôm qua đi họp mệt quá", "tuần trước mình đi Đà Lạt", "sáng nay ăn phở ngon ghê",
    "tối qua mình xem phim hay lắm", "con mèo nhà tôi dễ thương", "bạn thích màu gì", "hát cho tôi nghe đi",
    "đọc file báo cáo và cho tôi ý kiến", "sắp xếp thư mục Downloads", "mở file giáo án", "tìm file ảnh cưới",
    "viết lại đoạn này cho hay hơn", "tạo bảng tính chi tiêu", "làm thơ về mùa thu", "cho tôi công thức nấu phở",
    "ý tưởng quà sinh nhật cho mẹ", "nên học Python hay JavaScript", "giải bài toán này", "1 + 1 bằng mấy",
    "đổi 100 đô ra tiền việt", "giờ ở Nhật là mấy giờ", "đếm ngược 5 phút", "bấm giờ 25 phút", "hẹn giờ 10 phút",
    "đổi skin đi", "nói chuyện với tôi", "tôi đang buồn", "an ủi tôi đi", "bạn có nhớ tôi không", "hôm nay tôi vui lắm",
    "chiều nay nắng quá", "tối nay ăn gì nhỉ", "mai được nghỉ rồi vui quá", "cuối tuần này đẹp trời không",
    "thứ 6 là ngày gì", "ngày 20/11 là ngày gì", "lúc nãy bạn nói gì", "2 tiếng rồi mà chưa xong", "đợi tôi 5 phút",
    "kiểm tra giúp tôi bài làm này đúng không", "đọc trang web này", "cái này là gì", "tôi nên làm gì bây giờ",
    "tôi chán quá", "kể về bạn đi", "Hina dễ thương ghê", "xin chào", "tạm biệt", "ngủ ngon nhé", "chúc buổi sáng tốt lành",
    "bạn có biết nấu ăn không", "giúp tôi viết caption cho ảnh", "gợi ý tên cho bộ ảnh", "phân tích file excel này",
    "tối nay trời lạnh", "sáng mai chắc mưa", "hôm nay là thứ mấy", "ủa sao vậy", "haha", "đúng rồi", "không phải",
]
EN_OTHER = [
    "hi Hina", "hello", "how are you", "what's your name", "tell me a joke", "thanks", "ok cool", "lol",
    "summarize this file", "translate this into Vietnamese", "write an email asking for leave", "fix the grammar here",
    "what's the weather tomorrow", "what time is it", "what day is it today", "how many days until Christmas",
    "I couldn't sleep until 3am", "yesterday's meeting was long", "last week I went to the beach", "I had pho this morning",
    "explain recursion", "search the web for camera prices", "what can you do", "I'm tired", "I'm bored", "cheer me up",
    "set a timer for 10 minutes", "start a 25 minute countdown", "change your outfit", "good night", "good morning",
    "which camera should I buy", "give me a recipe for pancakes", "what is 15% of 80", "it's so hot this afternoon",
    "tonight's dinner was great", "tomorrow is a holiday, yay", "what's the date on friday", "read this web page",
    "organize my downloads folder", "open the lesson plan", "write a poem about autumn", "you're cute",
]

# Combinations, so the classifier learns the pattern rather than single sentences.
VI_REQ_VERBS = ["tóm tắt", "dịch", "viết lại", "sửa", "giải thích", "phân tích", "đọc", "kiểm tra", "tìm", "mở", "so sánh",
                "viết", "soạn", "chỉnh", "đánh giá", "gợi ý", "liệt kê ý chính của", "nhận xét"]
VI_REQ_OBJ = ["file này", "bài báo này", "đoạn văn này", "email này", "trang web này", "bài thơ", "tài liệu này", "ảnh này",
              "bảng tính này", "slide này", "hợp đồng này", "đoạn code này", "câu này", "bài viết", "giáo án", "đề thi này"]
EN_REQ_VERBS = ["summarize", "translate", "rewrite", "fix", "explain", "analyze", "read", "check", "find", "open", "compare",
                "write", "review", "edit", "proofread"]
EN_REQ_OBJ = ["this file", "this article", "this paragraph", "this email", "this page", "a poem", "the document", "this photo",
              "this spreadsheet", "these slides", "this contract", "this code", "this sentence"]
VI_QUESTIONS = ["{x} là gì", "{x} bao nhiêu", "tại sao {x}", "{x} thế nào", "làm sao để {x}", "có nên {x} không", "bạn biết {x} không"]
VI_TOPICS = ["giá vàng", "tỉ giá đô", "trí tuệ nhân tạo", "máy ảnh full frame", "học tiếng Nhật", "nấu canh chua", "Python",
             "định luật Newton", "thuế thu nhập", "lương giáo viên", "thời tiết Đà Lạt", "bóng đá tối qua", "chụp ảnh chân dung"]
EN_QUESTIONS = ["what is {x}", "how much is {x}", "why is {x} so popular", "how does {x} work", "should I learn {x}",
                "tell me about {x}", "what's {x}"]
EN_TOPICS = ["machine learning", "a mirrorless camera", "Rust", "the stock market", "2 plus 2", "3 times 7", "the capital of Japan",
             "photosynthesis", "inflation", "a good lens for portraits", "15 percent of 200"]
VI_LIST_FRAMES = ["{t} tôi có việc gì", "{t} có lịch gì", "xem lịch {t}", "lịch {t} của tôi", "{t} có gì không",
                  "{t} tôi bận gì", "{t} phải làm gì", "những việc {t}", "kiểm tra lịch {t}", "xem giúp mình lịch {t}"]
VI_LIST_TIMES = ["hôm nay", "mai", "ngày mai", "thứ 6", "chiều nay", "tối nay", "tuần này", "tuần sau", "cuối tuần", "sáng mai", "thứ 2"]
EN_LIST_FRAMES = ["what have I got {t}", "what's on {t}", "what do I have {t}", "am I busy {t}", "show my schedule {t}",
                  "anything planned {t}", "what's my agenda {t}"]
EN_LIST_TIMES = ["today", "tomorrow", "on friday", "this week", "next week", "on thursday", "this afternoon", "tonight", "on monday"]
VI_DONE_EXTRA = ["{a} rồi", "mình {a} rồi nhé", "đã {a} xong", "vừa {a} xong", "{a} ok rồi", "xong vụ {a}"]
EN_DONE_EXTRA = ["I already {a}", "already did {a}", "{a}, done", "just finished {a}", "got {a} done", "{a} is finished"]

# ---------- Chinese ----------
ZH_ACT = ["开会", "去银行", "交报告", "给妈妈打电话", "看牙医", "吃药", "买牛奶", "交电费", "接孩子", "去健身房", "跑步",
          "学英语", "改作业", "备课", "订机票", "打扫房间", "洗衣服", "浇花", "喂猫", "和朋友吃饭", "面试", "去医院体检",
          "交房租", "拍婚纱照", "修照片", "给客户发照片", "参加婚礼", "复习考试", "写博客", "回邮件", "开家长会", "交作业",
          "交论文", "体检", "给老师回邮件", "取快递", "寄快递", "还书", "理发", "去超市", "做饭", "看医生", "交学费"]
ZH_TIME = ["明天下午3点", "今晚8点", "明天早上", "周五", "下周一", "这个周末", "12月15日", "20号", "下午两点半", "30分钟后",
           "两个小时后", "后天", "明天", "星期三上午10点", "今天中午12点", "晚上7点", "下个月", "3天后", "明晚", "礼拜六",
           "下周三", "下周五", "这周四", "周日", "后天上午", "明天晚上九点", "月底", "下星期二"]
ZH_ADD = ["提醒我{t}{a}", "{t}提醒我{a}", "{t}{a}", "{t}要{a}", "我{t}要{a}", "记得{t}{a}", "别忘了{t}{a}",
          "帮我记一下：{t}{a}", "{t}有{a}", "安排{t}{a}", "{a}，{t}", "{t}得{a}", "请提醒我{t}{a}", "{t}我需要{a}"]
ZH_ADD_NOTIME = ["提醒我{a}", "记得{a}", "我需要{a}", "帮我记一下{a}", "待办：{a}", "别忘了{a}"]
ZH_LIST = ["今天有什么安排", "明天我要做什么", "这周有什么任务", "看看今天的日程", "我还有什么没做", "今天的待办",
           "下周一有什么事", "今天忙吗", "有什么截止日期吗", "明天的日程", "我今天有什么事", "周末有安排吗", "帮我看看日历",
           "还有哪些任务", "这周还有哪些事", "哪些事情还没做", "列出我的任务", "明天有事吗", "下周有什么安排", "今天要干嘛"]
ZH_DONE = ["{a}做完了", "我已经{a}了", "{a}完成了", "搞定{a}了", "{a}好了", "已经{a}", "把{a}标记为完成", "刚{a}完"]
ZH_OTHER = ["你好", "你叫什么名字", "讲个笑话", "谢谢", "今天天气真冷", "明天天气怎么样", "现在几点了", "今天星期几",
            "帮我总结这个文件", "翻译这段话", "写一封邮件", "解释一下这个概念", "我好累", "好无聊", "晚安", "早上好",
            "昨天开会好累", "上周我去了海边", "今天早上吃了面", "你会做饭吗", "推荐一部电影", "这个相机怎么样",
            "15乘7等于多少", "搜索一下金价", "倒计时5分钟", "换个衣服吧", "你真可爱", "我心情不好", "读一下这个网页",
            "整理下载文件夹", "写一首诗", "明天放假太好了", "下午好热啊",
            "今天好冷", "明天会下雨吗", "今天天气不错", "昨天好累", "这周好忙啊", "周末去哪玩好"]
# ---------- Japanese ----------
JA_ACT = ["会議", "銀行に行く", "レポートを提出する", "母に電話する", "歯医者", "薬を飲む", "牛乳を買う", "電気代を払う",
          "子供を迎えに行く", "ジムに行く", "ランニング", "英語の勉強", "採点", "授業の準備", "航空券を予約する", "部屋の掃除",
          "洗濯", "植物に水をやる", "猫にえさをやる", "友達と夕食", "面接", "健康診断", "家賃を払う", "写真の編集",
          "写真をお客さんに送る", "結婚式に行く", "試験勉強", "メールの返信", "保護者会"]
JA_TIME = ["明日の15時", "今夜8時", "明日の朝", "金曜日", "来週の月曜日", "今週末", "12月15日", "20日", "午後2時半", "30分後",
           "2時間後", "明後日", "明日", "水曜日の午前10時", "今日の昼12時", "夜7時", "来月", "3日後", "土曜日の夕方"]
JA_ADD = ["{t}に{a}をリマインドして", "{t}に{a}", "{t}{a}", "{a}を{t}にリマインドして", "{t}は{a}", "{t}に{a}があります",
          "{t}に{a}の予定", "忘れずに{t}に{a}", "{t}に{a}って教えて", "{t}{a}を予定に入れて", "ヒナ、{t}に{a}をリマインドして"]
JA_ADD_NOTIME = ["{a}をリマインドして", "{a}を忘れないように", "やること：{a}", "{a}を追加して", "{a}を予定に入れて"]
JA_LIST = ["今日の予定は", "明日は何がある", "今週のタスクを見せて", "まだやってないことは", "今日やることは", "来週の月曜日の予定",
           "今日は忙しい", "締め切りある", "明日の予定を教えて", "予定を確認して", "週末の予定は", "タスク一覧",
           "今週のタスクは", "残りのタスクは", "明日何かある", "来週の予定を見せて"]
JA_DONE = ["{a}終わった", "{a}が終わりました", "{a}完了", "もう{a}した", "{a}済み", "{a}を完了にして", "{a}やったよ"]
JA_OTHER = ["こんにちは", "名前は何", "冗談を言って", "ありがとう", "今日は寒いね", "明日の天気は", "今何時", "今日は何曜日",
            "このファイルを要約して", "これを翻訳して", "メールを書いて", "説明して", "疲れた", "退屈", "おやすみ", "おはよう",
            "昨日の会議は長かった", "先週海に行った", "今朝ラーメンを食べた", "料理できる", "映画をおすすめして",
            "このカメラどう思う", "15かける7は", "金の値段を検索して", "5分のタイマー", "着替えて", "かわいいね", "元気ない",
            "このページを読んで", "詩を書いて", "明日は休みでうれしい", "午後は暑いね",
            "今日はすごく暑い", "今日は寒すぎる", "明日は雨かな", "昨日は疲れた", "今週は忙しかった", "週末どこ行こう"]

PREFIX_NOISE = ["", "", "", "Hina ơi, ", "ê ", "à ", "ừm ", "này ", "Hina, "]
SUFFIX_NOISE = ["", "", "", " nhé", " nha", " nhé Hina", " đi", "!", ".", " với", " giúp mình"]
EN_PREFIX = ["", "", "", "hey ", "Hina, ", "ok ", "please "]
EN_SUFFIX = ["", "", "", " please", "!", ".", " thanks"]


def vi_noise(s: str, kind: str) -> str:
    p = random.choice(PREFIX_NOISE)
    suf = random.choice(SUFFIX_NOISE) if kind != "list" else random.choice(["", "", "?", " nhỉ", " vậy", " Hina"])
    return (p + s + suf).strip()


def en_noise(s: str, kind: str) -> str:
    p = random.choice(EN_PREFIX)
    suf = random.choice(EN_SUFFIX) if kind != "list" else random.choice(["", "?", "?"])
    return (p + s + suf).strip()


rows: set[tuple[str, str]] = set()


def add(label: str, s: str) -> None:
    s = " ".join(s.split())
    if s:
        rows.add((label, s))


for _ in range(1100):
    add("add", vi_noise(random.choice(VI_ADD_FRAMES).format(a=random.choice(VI_ACTIVITIES), t=random.choice(VI_TIMES)), "add"))
for _ in range(220):
    add("add", vi_noise(random.choice(VI_ADD_NOTIME).format(a=random.choice(VI_ACTIVITIES)), "add"))
for _ in range(550):
    add("add", en_noise(random.choice(EN_ADD_FRAMES).format(a=random.choice(EN_ACTIVITIES), t=random.choice(EN_TIMES)), "add"))
for _ in range(120):
    add("add", en_noise(random.choice(EN_ADD_NOTIME).format(a=random.choice(EN_ACTIVITIES)), "add"))

for s in VI_LIST:
    for _ in range(6):
        add("list", vi_noise(s, "list"))
for s in EN_LIST:
    for _ in range(5):
        add("list", en_noise(s, "list"))

for _ in range(420):
    add("done", vi_noise(random.choice(VI_DONE).format(a=random.choice(VI_ACTIVITIES)), "done"))
for _ in range(200):
    add("done", en_noise(random.choice(EN_DONE).format(a=random.choice(EN_ACTIVITIES)), "done"))

for s in VI_OTHER:
    for _ in range(7):
        add("other", vi_noise(s, "other"))
for s in EN_OTHER:
    for _ in range(6):
        add("other", en_noise(s, "other"))

for _ in range(500):
    add("other", vi_noise(f"{random.choice(['', 'giúp tôi ', 'giúp mình ', 'bạn ', 'Hina '])}{random.choice(VI_REQ_VERBS)} {random.choice(VI_REQ_OBJ)}", "other"))
for _ in range(300):
    add("other", en_noise(f"{random.choice(['', 'can you ', 'please '])}{random.choice(EN_REQ_VERBS)} {random.choice(EN_REQ_OBJ)}", "other"))
for _ in range(300):
    add("other", vi_noise(random.choice(VI_QUESTIONS).format(x=random.choice(VI_TOPICS)), "list"))
for _ in range(200):
    add("other", en_noise(random.choice(EN_QUESTIONS).format(x=random.choice(EN_TOPICS)), "list"))
for _ in range(400):
    add("list", vi_noise(random.choice(VI_LIST_FRAMES).format(t=random.choice(VI_LIST_TIMES)), "list"))
for _ in range(250):
    add("list", en_noise(random.choice(EN_LIST_FRAMES).format(t=random.choice(EN_LIST_TIMES)), "list"))
for _ in range(250):
    add("done", vi_noise(random.choice(VI_DONE_EXTRA).format(a=random.choice(VI_ACTIVITIES)), "done"))
for _ in range(200):
    a = random.choice(EN_ACTIVITIES)
    add("done", en_noise(random.choice(EN_DONE_EXTRA).format(a=a), "done"))

ZH_END = ["", "", "", "吧", "哦", "。", "！", "，谢谢"]
JA_END = ["", "", "", "ね", "。", "！", "ください"]
for _ in range(700):
    add("add", random.choice(ZH_ADD).format(a=random.choice(ZH_ACT), t=random.choice(ZH_TIME)) + random.choice(ZH_END))
for _ in range(120):
    add("add", random.choice(ZH_ADD_NOTIME).format(a=random.choice(ZH_ACT)) + random.choice(ZH_END))
for _ in range(700):
    add("add", random.choice(JA_ADD).format(a=random.choice(JA_ACT), t=random.choice(JA_TIME)) + random.choice(JA_END))
for _ in range(120):
    add("add", random.choice(JA_ADD_NOTIME).format(a=random.choice(JA_ACT)) + random.choice(JA_END))
for s_ in ZH_LIST:
    for e in ["", "？", "?", "呢", "吗"]:
        add("list", s_ + e)
for s_ in JA_LIST:
    for e in ["", "？", "?", "ですか", "かな"]:
        add("list", s_ + e)
for _ in range(300):
    add("done", random.choice(ZH_DONE).format(a=random.choice(ZH_ACT)) + random.choice(["", "。", "！", "了"]))
for _ in range(300):
    add("done", random.choice(JA_DONE).format(a=random.choice(JA_ACT)) + random.choice(["", "。", "！", "よ"]))
for t in ["今日", "明日", "来週", "週末", "月曜日", "明後日"]:
    for f in ["{t}のやることを見せて", "{t}のタスクを教えて", "{t}の予定を見せて", "{t}は何をすればいい", "{t}のスケジュールは"]:
        add("list", f.format(t=t))
for t in ["今天", "明天", "下周", "周末", "周一", "后天"]:
    for f in ["给我看看{t}的任务", "{t}要做哪些事", "{t}的日程是什么", "{t}有什么要做的"]:
        add("list", f.format(t=t))
for s_ in ZH_OTHER:
    for e in ["", "。", "？", "！", "呀", "啊"]:
        add("other", s_ + e)
for s_ in JA_OTHER:
    for e in ["", "。", "？", "！", "よ", "ね"]:
        add("other", s_ + e)

out = sorted(rows)
OUT.write_text("".join(f"{label}\t{s}\n" for label, s in out), encoding="utf-8")
counts = {k: sum(1 for l, _ in out if l == k) for k in ("add", "list", "done", "other")}
print(f"{len(out)} sentences -> {OUT}: {counts}")
