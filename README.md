# Shotwin

Shotwin is a native Windows screenshot editor built in Rust. Capture a screen, a region, or a window, then annotate, redact, copy, or save the image locally.

## Use Shotwin

| Action | Default shortcut | What happens |
| --- | --- | --- |
| Screen | Ctrl+Shift+3 | Capture the display under the pointer |
| Region | Ctrl+Shift+4 | Drag directly on the live desktop across one or more monitors |
| Window | Ctrl+Shift+5 | Point at a visible window to outline it, then click to capture it |
| Copy | Ctrl+C | Copy the current image as PNG and CF_DIBV5 |
| Save to Desktop | Ctrl+S | Write a new PNG named Shotwin-yyyymmdd-hhmmss.png using local time |

Esc cancels the live selector. In Region, Enter anchors the rectangle and Enter again captures it. Arrow keys move by 1 pixel and Shift+arrow moves by 10. In Window, Enter captures the window under the pointer. The Capture screen shows the active shortcut for each mode. If Windows rejects a preferred chord, Shotwin tries a free function-key chord. The Shortcuts menu lets you set each preferred chord independently. Ctrl+S uses the Windows Desktop known folder, including redirected locations. If that exact timestamp already exists, Shotwin reports the collision and preserves the file. Save As supports PNG, JPEG and WebP.

After capture, the top toolbar groups sharing commands and the Navigate, Annotate, Conceal, and Measure tools. Inspect is selected on a new capture. Annotate includes double-headed arrows and filled rectangles. Use Image to rotate, flip, add a gradient background, or run recognition. The color picker shows a copyable hex value. Hover over any toolbar icon to reveal its action. While dragging, drawing tools preview the shape and blur or pixelate display a labeled dashed selection. Text supports Thai input and Thai combining marks in saved images. Ctrl+Z and Ctrl+Y step through the bounded raster history. Pin opens a topmost snapshot. The Image menu includes QR and Windows OCR with optional language tags. OCR requires a signed, installed MSIX with package identity and the selected Windows OCR language. Inspect recognition boxes and solid redaction before sharing.

Close the editor with **Back to Capture** or the title-bar **X** to return to Capture. **Resume editing** reopens the most recent image and its undo history while the app is running. Starting a new capture replaces that image once the capture succeeds. Close from the Capture screen or choose **Exit** in the tray to quit.

## Build and package

Shotwin is licensed under the [MIT License](LICENSE). Tag a release as `v*` to publish a standalone Windows x64 executable, its SHA-256 checksum, and a portable ZIP; see the [publishing guide](docs/publishing.md). The executable is unsigned.

Use Windows 11 x64, Rust MSVC and the Visual Studio Desktop development with C++ workload. Use the Windows SDK for MSIX.

    cargo run --locked
    cargo fmt --all -- --check
    cargo clippy --locked --all-targets -- -D warnings
    cargo test --locked
    cargo build --locked --release
    pwsh -File packaging/build-msix.ps1

The standalone program is `target/release/shotwin.exe`. If that executable is running, exit its instance before rebuilding or use `cargo build --locked --release --target x86_64-pc-windows-msvc` to build an executable at a separate path. The packaging script emits target/Shotwin-x64.msix by default. Supply an available code-signing certificate thumbprint and matching publisher for a signed MSIX. See [development and verification](docs/development.md) for details. [Publishing checklist](docs/publishing.md) · [Architecture design archive](docs/design.md) · [Low-level design archive](docs/low-level-design.md) · [Diagrams archive](docs/diagrams.html)

---

# ภาษาไทย

Shotwin เป็นโปรแกรมจับและแก้ภาพแบบ native บน Windows เขียนด้วย Rust และประมวลผลภาพกับข้อความบนเครื่อง

| คำสั่ง | คีย์ลัดเริ่มต้น | ผลลัพธ์ |
| --- | --- | --- |
| Screen | Ctrl+Shift+3 | จับจอใต้เคอร์เซอร์ |
| Region | Ctrl+Shift+4 | ลากบนเดสก์ท็อปจริง ข้ามจอได้ |
| Window | Ctrl+Shift+5 | ชี้ให้เห็นกรอบ แล้วคลิกหน้าต่างที่จะจับ |
| Copy | Ctrl+C | คัดลอกภาพปัจจุบันเข้า clipboard |
| Save to Desktop | Ctrl+S | บันทึก PNG ลง Desktop ด้วยชื่อ Shotwin-yyyymmdd-hhmmss.png ตามเวลาท้องถิ่น |

กด Esc เพื่อยกเลิกตัวเลือกบนจอ ใน Region ใช้ Enter ยึดมุมแรกและกดอีกครั้งเพื่อจับภาพ ลูกศรขยับ 1 pixel และ Shift+ลูกศรขยับ 10 pixel ใน Window ใช้ Enter จับหน้าต่างใต้เคอร์เซอร์ หน้า Capture แสดงคีย์ที่ใช้งานจริงของแต่ละโหมด เมื่อ Windows ปฏิเสธคีย์ที่ตั้งไว้ โปรแกรมจะลองใช้คีย์กลุ่ม F ที่ว่าง สามารถเปลี่ยนคีย์ของแต่ละโหมดจากเมนู Shortcuts ได้ Ctrl+S ใช้ตำแหน่ง Desktop จาก Windows จึงรองรับ Desktop ที่ย้ายตำแหน่ง หากชื่อซ้ำในวินาทีเดียวกัน โปรแกรมแจ้งและเก็บไฟล์เดิมไว้ Save As รองรับ PNG, JPEG และ WebP

หลังจับภาพ แถบด้านบนรวมคำสั่งส่งออกและกลุ่ม Navigate, Annotate, Conceal และ Measure. โปรแกรมเริ่มที่ Inspect เพื่อดูภาพ กลุ่ม Annotate มีลูกศรสองหัวและสี่เหลี่ยมทึบ เมนู Image ใช้หมุน กลับด้าน ใส่พื้นหลัง และอ่านข้อมูลจากภาพ เครื่องมือดูสีแสดงค่า HEX ที่กดคัดลอกได้ ชี้เมาส์บนไอคอนเพื่อดูชื่อเครื่องมือ ขณะลากจะเห็นตัวอย่างเส้นหรือรูปทรง และ Blur/Pixelate แสดงกรอบเส้นประพร้อมชื่อ เครื่องมือ Text รองรับภาษาไทยและการจัดตำแหน่งสระกับวรรณยุกต์ในภาพที่ส่งออก Ctrl+Z/Y ใช้ undo/redo และ Pin เปิดภาพแบบอยู่ด้านบน เมนู Image ใช้อ่าน QR และ OCR โดย OCR ต้องติดตั้ง MSIX ที่เซ็นแล้วและมีภาษา OCR บน Windows ให้ตรวจกรอบข้อความกับผลปิดทับก่อนแชร์

กด **Back to Capture** หรือปุ่ม **X** จาก Editor เพื่อกลับหน้า Capture กด **Resume editing** เพื่อเปิดภาพล่าสุดและประวัติ undo ขณะที่โปรแกรมยังทำงาน เมื่อจับภาพใหม่สำเร็จจึงแทนที่ภาพเดิม ปิดจากหน้า Capture หรือเลือก **Exit** ใน tray เพื่อออกจากโปรแกรม

Shotwin ใช้ MIT License ดู [LICENSE](LICENSE) เมื่อสร้าง tag รูปแบบ `v*` workflow จะเผยแพร่ executable Windows x64 แยกไฟล์ พร้อม SHA-256 checksum และ portable ZIP โดย executable ยังไม่เซ็น ดู [คู่มือเผยแพร่](docs/publishing.md) ใช้คำสั่ง Build และ MSIX ในส่วนภาษาอังกฤษ รายละเอียดการเซ็นและการตรวจสอบอยู่ใน [คู่มือพัฒนา](docs/development.md) · [แบบสถาปัตยกรรมเดิม](docs/design.md) · [แบบ Low-Level เดิม](docs/low-level-design.md) · [แผนภาพเดิม](docs/diagrams.html)
