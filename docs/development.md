# Development and verification

## Current implementation

The Rust desktop shell owns UI state and routes global hotkeys and tray actions. A capture worker creates a translucent Win32 layered window over the physical desktop. Region and Window selection perform no capture while active. The worker closes the overlay, then uses WGC to acquire the selected monitor intersections or HWND. Region joins monitor intersections in physical coordinates and keeps desktop gaps transparent. HWND selection uses visible top-level window z-order, rejects Shotwin and cloaked windows, and revalidates HWND/PID before capture.

- src/main.rs coordinates UI, the editor, pins, recognition and worker results.
- src/overlay.rs owns the native selection message loop and pointer handling.
- src/capture.rs resolves Screen, Region, and Window targets and acquires WGC frames.
- src/editor.rs applies raster tools, shapes Thai text and bounds undo memory. src/editor_ui.rs renders toolbar icons and live tool previews.
- src/image_ops.rs validates crop and region bounds.
- src/output.rs publishes PNG/DIBV5 and sets clipboard history/cloud exclusion before the actual payload. Save publishes a completed temporary file without replacing the destination.
- src/recognition.rs calls Windows OCR and decodes QR offline.
- src/settings.rs stores preferred shortcut bindings in Local AppData and reads the three capture chords from legacy four-binding settings.
- packaging/build-msix.ps1 validates the package with MakeAppx and optionally signs it with SignTool.

## Packaging

For unsigned validation run the script as shown in the README. To sign, pass the certificate subject as Publisher and its code-signing thumbprint as CertificateThumbprint. The certificate must already be available and trusted for the intended deployment. The script does not provision trust and refuses to overwrite an existing output package. Choose OutputPath for each build.

    pwsh -File packaging/build-msix.ps1 -Publisher "CN=Your Publisher" -CertificateThumbprint YOUR_THUMBPRINT -OutputPath ./target/Shotwin-signed.msix

Windows OCR is verified independently from QR and needs an installed, signed MSIX plus language support. The unpackaged executable reports OCR capability errors at runtime. [Windows OCR requirements](https://learn.microsoft.com/en-us/uwp/api/windows.media.ocr)

## Verification

Run the commands in the README. Three smoke tests need an unlocked interactive desktop. The live Region and Window tests temporarily move and restore the pointer. They assert geometry or a valid frame without storing captured pixels.

    cargo test --locked captures_display_under_cursor -- --ignored
    cargo test --locked live_region_can_be_selected_and_captured -- --ignored
    cargo test --locked live_window_can_be_selected_and_captured -- --ignored

For release acceptance, drag a Region across different DPI monitors, click an overlapped window and compare the result to the selected HWND, try all three shortcuts with the app in the background and check the active binding displayed when a preferred chord is already registered. Close the editor, resume the latest image, start a new capture, then test copy in Paint and Ctrl+S with a redirected Desktop. Run the signed build with installed OCR languages, test opaque masks and signed-package upgrade on Windows.

## Remaining parity and release gates

The current app uses raster undo and simplified precision and presentation tools. HDR has no explicit color pipeline. The historical design includes broader capture modes that are outside the current release. The architecture target also includes quick preview popups, richer precision and presentation controls, document/layer history, drag-out, local image history, startup behavior, and optional S3 upload. Screen protection, mixed-DPI and HDR hardware certification, packaged OCR, and production signing require release validation. The project is initialized locally for Git and follows the owner's choice of distribution license and signing identity.

---

# การพัฒนาและตรวจสอบ

## ส่วนประกอบที่ใช้งานจริง

หน้าต่าง Rust จัดการ UI, คีย์ลัด และ tray. ตัวเลือกเป็นหน้าต่าง Win32 โปร่งแสงบนเดสก์ท็อป ระหว่างเลือก Region หรือ Window โปรแกรมยังไม่จับภาพ เมื่อเลือกเสร็จจึงปิด overlay และใช้ WGC จับภาพของพื้นที่หรือ HWND. Region ประกอบส่วนของแต่ละจอตามพิกัด physical pixel และให้ช่องว่างระหว่างจอโปร่งใส Window ตรวจลำดับหน้าต่างที่มองเห็น กรองหน้าต่าง Shotwin กับหน้าต่าง cloaked และตรวจ HWND/PID ซ้ำก่อนจับ

- src/main.rs จัดการ UI, editor, pin, recognition และผลจาก worker
- src/overlay.rs ดูแล Win32 message loop และการเลือกด้วยเมาส์
- src/capture.rs ระบุเป้าหมาย Screen, Region และ Window และอ่านเฟรม WGC
- src/editor.rs แก้ภาพ raster จัดวางข้อความไทย และจำกัดหน่วยความจำ undo ส่วน src/editor_ui.rs แสดงไอคอนและพรีวิวเครื่องมือ
- src/image_ops.rs ตรวจขอบ crop และพื้นที่จับภาพ
- src/output.rs เขียน PNG/DIBV5 และสั่งให้ Windows ยกเว้น clipboard history/cloud ก่อนเผยแพร่ข้อมูลจริง บันทึกไฟล์ผ่านไฟล์ชั่วคราวโดยรักษาไฟล์เดิม
- src/recognition.rs ใช้ Windows OCR และถอด QR บนเครื่อง
- src/settings.rs เก็บคีย์ลัดใน Local AppData และย้ายค่าของสามโหมดจากไฟล์เดิมที่มีสี่คีย์
- packaging/build-msix.ps1 ตรวจและสร้าง MSIX ด้วย MakeAppx และเซ็นด้วย SignTool เมื่อให้ใบรับรอง

## สร้างแพ็กเกจและทดสอบ

ใช้คำสั่งในส่วนภาษาอังกฤษ หากต้องการเซ็น MSIX ให้ใช้ Publisher ตรงกับ subject ของ certificate และกรอก thumbprint ของ certificate ที่มีและเชื่อถืออยู่แล้ว สคริปต์ไม่ตั้งค่า trust และเก็บไฟล์ปลายทางเดิม หากจะสร้างซ้ำให้ระบุ OutputPath ใหม่ OCR ต้องใช้แพ็กเกจที่ติดตั้งและมีภาษาใน Windows ส่วน QR ใช้ได้จาก executable ปกติ

การตรวจ Region บนเดสก์ท็อปจะขยับตำแหน่งเมาส์ชั่วคราวแล้วคืนค่าเดิม การตรวจยืนยันขนาดภาพและไม่จัดเก็บ pixel ที่จับได้ การรับรอง release ต้องทดสอบหลายจอและหลาย DPI, Window ที่ถูกบัง, การเปลี่ยนคีย์ลัด, paste และ Desktop ที่ redirect, คีย์ลัดจากหน้าต่างอื่น การปิด Editor กลับหน้า Capture การเปิดภาพเดิมด้วย Resume editing และ OCR ในแพ็กเกจที่เซ็นแล้ว

## งานที่ยังอยู่ในแผน

รุ่นปัจจุบันใช้ raster undo และเครื่องมือวัดและแต่งภาพขั้นพื้นฐาน ส่วน HDR ยังต้องตรวจตามฮาร์ดแวร์ แบบเดิมมีโหมดจับภาพเพิ่มเติมนอกขอบเขตรุ่นปัจจุบัน แบบเต็มยังมี quick preview popup, เครื่องมือวัดและแต่งภาพเพิ่มเติม, ประวัติแบบ document/layer, drag-out, ประวัติภาพในเครื่อง, การเริ่มพร้อม Windows และตัวเลือก S3. การเซ็นสำหรับเผยแพร่และการเลือก license เป็นการตัดสินใจของเจ้าของโปรเจกต์
