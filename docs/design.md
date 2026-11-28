# Shotwin — Product and Architecture Design

> Historical design baseline. See the [README](../README.md) and [development guide](development.md) for current behavior and supported capture modes.
>
> เอกสารนี้เก็บแบบเดิม อ่าน [README](../README.md) และ [คู่มือพัฒนา](development.md) สำหรับพฤติกรรมและโหมดที่รองรับในรุ่นปัจจุบัน

[Low-Level Design](low-level-design.md) · [C4 and UML](diagrams.html) · [Current implementation](development.md)

This document describes the target product. The running preview and verified behavior are recorded in the development guide. The implementation language has been revised to Rust.

The approved live selection UX supersedes the frozen-first Region path in the architecture baseline. Region and Window select directly on the desktop. Capture starts after confirmation. Ctrl+C copies the active image and Ctrl+S writes Shotwin-yyyymmdd-hhmmss.png to the Windows Desktop known folder.

**ภาษาไทย** แบบ UX ล่าสุดให้ Region และ Window เลือกบนเดสก์ท็อปก่อนจับภาพ Ctrl+C คัดลอกภาพ และ Ctrl+S บันทึก Shotwin-yyyymmdd-hhmmss.png ลง Desktop ตามตำแหน่งที่ Windows รายงาน

## Product intent and parity

Shotwin is an offline-first native Windows utility for people who frequently capture, inspect, annotate, and share screenshots. Shottr informs the fast capture-to-action workflow and precise pixel tools. Savvyshot informs Windows entry points and post-capture UX. Shotwin has its own visual design. [Shottr](https://shottr.cc/) · [Savvyshot](https://savvyshot.app/docs)

| Requirement | Target |
| --- | --- |
| SW-01 capture | Region, Window, Screen, All Displays, delay and repeat region |
| SW-02 actions | Quick preview, copy, edit, save, pin, and later drag-out and combine |
| SW-03 precision | Loupe, pixel nudge, anchored zoom, ruler and color picker |
| SW-04 editor | Crop, shapes, arrows, text, pen, highlights, steps, undo/redo, solid redact, blur and erase |
| SW-05 pin | Always-on-top snapshot, opacity, zoom and close |
| SW-06 recognition | Offline OCR, QR, and user-reviewed text masks |
| SW-07 scrolling | Manual vertical stitching, then explicitly started auto-scroll on supported surfaces |
| SW-08 presentation | Padding, background, shadow and overlays |
| SW-09 retention | Optional local history, followed by evaluation of opt-in upload |
| SW-10 Windows | Tray, keyboard access, hotkeys, MSIX, accessibility and privacy |

## Windows UX

Use independently configurable global shortcuts. Ctrl+Shift+3 captures the current display, Ctrl+Shift+4 freezes the desktop for Region, Ctrl+Shift+5 opens target selection for Window, and Ctrl+Shift+6 opens Scrolling Area selection. All Displays is a separate command. Tray actions remain available when hotkey registration conflicts. Manual scrolling defaults to the selected display and viewport. Start Auto requires an explicit user action and a supported target.

Quick preview offers Copy, Edit, Save, Pin, and Dismiss without stealing focus. An eight-second idle timeout hides only the card. The editor uses a central canvas, a collapsible left tool strip, output actions at the top, and zoom and pixel coordinates in the status bar. A pin shows a flattened revision as captured when the user invoked Pin. Use accessible labels, visible keyboard focus, light/dark/high contrast, and independently maintained English and Thai strings.

## Architecture

| Decision | Target |
| --- | --- |
| ADR-01 | Rust native executable. Isolate Windows FFI, GPU ownership and window lifecycle from image and document logic. Reassess the UI adapter against desktop accessibility and footprint goals |
| ADR-02 | WGC for monitor and HWND. A potential DXGI fallback is restricted to qualified SDR monitor capability failures |
| ADR-03 | Windows 11 x64 standard-user desktop app. Package identity for the Windows OCR design and signed per-user MSIX for distribution |
| ADR-04 | Immutable source and revisioned operations with a bounded history, plus one render graph for preview and export |
| ADR-05 | Offline operation, versioned JSON settings, latest image in RAM, and opt-in history |
| ADR-06 | Capture and stitch a live, user-selected viewport locally. Stop or surface partial results when alignment confidence falls |
| ADR-07 | SDR sRGB output. Capture HDR with a verified FP16 path and tone map before compositing |

The C4 views show the Windows boundary, a single executable, package LocalState, in-process components, capture contracts, and deployment. The UML views cover document revisions and critical behavior.

## Release plan and quality gates

| Stage | Scope and gate |
| --- | --- |
| 0 feasibility | WGC, frozen preview, mixed DPI, HDR, self-exclusion, package identity and clipboard checks |
| A core preview | Capture, preview, editor basics, output, pins, keyboard access and package upgrade |
| B Shottr workflows | Four capture entry points, pixel tools, OCR/QR, manual scroll and qualified auto-scroll |
| C extended parity | Presentation, drag-out, combine and opt-in retention |
| D optional upload | Review explicit consent, endpoint trust, credentials, object lifecycle and deletion before choosing scope |

Measure warm p95 of 220 ms from hotkey to region overlay and 250 ms from selection confirmation to preview on a single SDR 4K display. Targets also include 75 MiB idle working set, a 20 ms p95 editor frame time, and 600 MiB peak private bytes in the specified long-scroll scenario. Treat these as design goals until measured on a release build. The Thai section provides the full feature matrix, interaction specifics and benchmark protocol.

---
# Shotwin — Product & Architecture Design

ข้อเสนอสำหรับทบทวน · 28 พฤศจิกายน 2026
[Low-Level Design](low-level-design.md) · [C4 และ UML](diagrams.html)

## เป้าหมาย

Shotwin เป็น native Windows screenshot utility สำหรับนักพัฒนา นักออกแบบ และผู้ที่ต้องสื่อสารด้วยภาพบ่อย ๆ ความใกล้เคียง Shottr วัดจากจำนวนขั้นตอน ความเร็ว ความแม่นยำในการเลือกและวัด pixel และความครบของเครื่องมือแก้ภาพ ใช้ Savvyshot อ้างอิง workflow บน Windows แล้วออกแบบหน้าตา ไอคอน และการจัดวางของ Shotwin เอง

Native ในข้อเสนอนี้หมายถึง Windows desktop executable ที่ใช้ Win32, WinRT และ DirectX โดยตรง ประมวลผลบน CPU/GPU ในเครื่อง การเทียบสองผลิตภัณฑ์อิงเอกสารสาธารณะ การทดลองใช้งานและวัดความเร็วจริงอยู่ในแผน validation

## Feature parity

| ID | Workflow | พฤติกรรมอ้างอิง | ข้อเสนอ Shotwin |
| --- | --- | --- | --- |
| SW-01 | Capture | ทั้งสองมี region, window, screen และคีย์ลัด Savvyshot มี delayed capture | A: region ข้ามจอ, window, จอปัจจุบัน, ทุกจอ, delay 3/5/10 วินาที และ repeat region |
| SW-02 | จัดการภาพหลังจับ | Shottr มี drag แทนไฟล์และเต็มจอแล้ว crop Savvyshot มี preview หรือ editor | A: preview พร้อม Copy/Edit/Save/Pin, routing ตั้งค่าได้, PNG/JPEG และ clipboard. C: drag-out และ quick combine |
| SW-03 | Pixel tools | Shottr เน้นซูมจริง วัด pixel และดูค่าสี | A: loupe และ nudge. B: zoom รอบ cursor, pixel grid, ruler, component measurement, HEX/RGB และ stamp ระยะ |
| SW-04 | Annotation | ทั้งสองมี markup | A: arrow, line, rectangle, ellipse, pen, text, highlight, step counter, crop, undo/redo และ solid redact. B: blur, pixelate และลบด้วยสีพื้น |
| SW-05 | Pin | ทั้งสองมีภาพลอยเหนือหน้าต่างอื่น | A: pin จาก preview/editor, move, zoom, opacity และซ่อนตอน capture |
| SW-06 | OCR และ QR | Shottr คัดลอกข้อความและอ่าน QR Savvyshot มี OCR สำหรับ auto-redaction | B: OCR ภาพหรือ selection, copy text, QR และ text-only redact ที่ตรวจ selection ได้. C: auto-redaction แบบแนะนำตำแหน่ง |
| SW-07 | Scroll capture | ทั้งสองมี stitching Shottr ระบุข้อจำกัด auto และมี manual | B: Scrolling Area มีคีย์ลัดแยก เข้าเลือก viewport ได้ทันที. ส่ง manual vertical capture ก่อน แล้วเพิ่ม auto เฉพาะพื้นผิวที่ผ่านการทดสอบ |
| SW-08 | รูปพร้อมแชร์ | ทั้งสองมี backgrounds ส่วน Savvyshot เพิ่ม device frame และ video export | C: padding, solid/gradient background, shadow, image overlay และ WebP เมื่อ codec ผ่านการทดสอบ |
| SW-09 | เก็บและแชร์ | Shottr มี upload แบบเลือกเปิด รวมถึง S3 | C: local history opt-in. D: ประเมิน S3-compatible upload แบบ opt-in |
| SW-10 | Windows integration | Savvyshot มี tray, global hotkey และ editor | A: tray, keyboard navigation, MSIX, startup opt-in, clipboard privacy, light/dark/high contrast |

A คือ Core Preview, B คือ Shottr workflows, C คือ Extended Parity และ D คือ Optional Upload. ประเมิน screen recording, video backgrounds และ device frame library ภายหลังเมื่อ workflow หลักครบ. [Shottr](https://shottr.cc/) · [Shottr Start Guide](https://shottr.cc/kb/startguide) · [Shottr Precision](https://shottr.cc/kb/precision) · [Shottr Scrolling Capture](https://shottr.cc/kb/scrollingcapture) · [Savvyshot Features](https://savvyshot.app/features) · [Savvyshot Capture Modes](https://www.savvyshot.app/docs/capturing/overview) · [Savvyshot Interface](https://www.savvyshot.app/docs/getting-started/interface-overview)

## UX และ interaction contract

| Surface | การเริ่มใช้งาน | การโต้ตอบและผลลัพธ์ |
| --- | --- | --- |
| Tray | เริ่มใน tray หลัง onboarding | Capture, Repeat, OCR, Settings และ Exit. แสดงสถานะคีย์ลัดและใช้เมนูจับภาพได้เมื่อคีย์ลัดชน |
| Capture overlay | Region หรือ Window | Crosshair, ขนาด px, loupe และ selection. ลากข้ามจอได้. ลูกศรขยับ 1 px, Shift+ลูกศร 10 px, Enter ยืนยัน, Esc ยกเลิก. Tab วนหน้าต่างใน Window mode |
| Quick preview | ค่าเริ่มต้นหลัง capture | Popup แบบไม่แย่ง focus ขนาดเป้าหมาย 300 DIP มุมล่างขวาของ work area บนจอที่เริ่มจับ. Copy, Edit, Save, Pin, Dismiss. ซ่อน card หลัง 8 วินาที เมื่อ hover หรือมี focus ให้หยุดเวลา. Last Capture ยังอยู่ใน RAM |
| Editor | จาก preview หรือ routing | Canvas กลาง, tool strip ด้านซ้ายที่ยุบได้, Copy/Save/Pin ด้านบน, status bar แสดง zoom และ pixel. Fit/100%, Space เพื่อ pan ชั่วคราว และ zoom รอบ cursor. เปิดได้สูงสุด 4 เอกสารภายใน memory budget |
| Pin | จาก preview หรือ editor | Topmost snapshot ของ revision ขณะสั่ง. Double-click เปิดภาพ flatten ใน editor. เมนูปรับ opacity 25–100%, Fit/100% และ unpin |
| Settings | จาก tray หรือ onboarding | Capture destination, shortcuts, clipboard privacy, startup, OCR language และ capability ของเครื่องพร้อมทางแก้ |

### ปุ่มลัดแยกตามโหมด

| Mode | Global hotkey เริ่มต้น | ผลเมื่อกด |
| --- | --- | --- |
| Region | Ctrl+Shift+4 | Freeze desktop แล้วเปิด overlay เลือกกรอบ ข้ามจอได้ |
| Window | Ctrl+Shift+5 | เปิดตัวเลือกหน้าต่าง แล้วจับ surface ของ HWND ที่ยืนยัน |
| Screen | Ctrl+Shift+3 | จับจอใต้ cursor ทันที คำสั่ง All Displays แยกต่างหาก |
| Scrolling Area | Ctrl+Shift+6 | เลือก viewport จอเดียว แล้วเริ่ม scroll capture ในโหมด Manual พร้อมปุ่ม Start Auto เมื่อ target รองรับ |

แต่ละ mode มีคีย์ลัดตั้งค่าได้แยกกันและมีคำสั่งคู่กันใน tray. เมื่อคีย์ลัดซ้ำกันใน Shotwin หรือ Windows จองไว้ ให้แจ้ง conflict ทีละคำสั่งและรักษาค่าที่ใช้งานเดิม. All Displays, delay, repeat และ OCR ตั้งคีย์ลัดเพิ่มได้.

Editor ใช้ Ctrl+C/S/Z/Y ตามมาตรฐาน Windows. Ctrl+C ที่ canvas ส่งออกภาพใน crop ปัจจุบัน ขณะ edit text ให้คัดลอกตัวอักษร. Crop เปลี่ยน output เมื่อ commit. เมื่อเปิด preview จาก tray ด้วยคีย์บอร์ดให้ focus ปุ่มแรก. ปุ่มมี accessible name, visible focus และใช้ข้อความร่วมกับ icon สำหรับสถานะสำคัญ.

ภาพลักษณ์ใช้ Segoe UI, icon แบบเส้น, พื้น neutral และ azure accent สำหรับ selection และ action หลัก. Overlay ใช้เส้นขอบสองชั้นเพื่ออ่านได้บนพื้นสว่างและมืด. เสนอ English และ Thai สำหรับ UI โดยแยก string resources ตั้งแต่ A. ภาษา OCR ขึ้นกับความพร้อมของ engine บนเครื่อง.

## Architecture decisions

| ADR | ข้อเสนอ | เหตุผลและผลที่ต้องรับ |
| --- | --- | --- |
| ADR-01 | Rust, Windows API bindings, D3D11, Direct2D, DirectWrite, WIC ใน process เดียว | คุม HWND, DPI และ GPU lifetime. ต้องทำ focus และ UI Automation สำหรับ canvas/overlay. เก็บ WinUI 3/C++ เป็นทางเลือกสำหรับ UI chrome หาก native accessibility ใช้เวลาสูงและ footprint ยังผ่านเกณฑ์ |
| ADR-02 | Windows.Graphics.Capture (WGC) เป็นเส้นหลักทั้ง HWND และ HMONITOR | เสนอ DXGI Desktop Duplication เฉพาะ monitor SDR/region เมื่อ WGC มี capability failure ที่จำแนกได้และยังรักษา cursor, alpha และ privacy contract. Window capture ใช้ semantics ของ WGC |
| ADR-03 | Signed per-user MSIX, standard user, Windows 11 x64 ก่อน | Desktop Windows.Media.Ocr ต้องมี package identity. ใช้ 24H2 เป็น API floor เชิงสถาปัตยกรรม และตรวจ edition/servicing ในวัน release. ARM64 หลังตรวจ dependencies |
| ADR-04 | Immutable source + operations + bounded history | ลดการ copy ทั้งภาพเมื่อแก้ annotation. ใช้ renderer graph เดียวสำหรับ preview และ output พร้อมลำดับ effects ที่กำหนดไว้ |
| ADR-05 | Offline-first, JSON settings, ภาพล่าสุดใน RAM | สร้างไฟล์ภาพเมื่อผู้ใช้สั่ง Save. เพิ่ม local history แบบ opt-in ใน C. ช่องทางแจกจ่ายเป็น milestone decision |
| ADR-06 | Stitch จาก viewport ที่ผู้ใช้เลือก | ใช้ได้ข้ามแอปโดยไม่พึ่ง extension. ต้องจัดการ dynamic content, ambiguity และ partial result |
| ADR-07 | SDR sRGB เป็น output contract ของ A/B | WGC HDR ใช้ FP16 และ tone-map เป็น SDR. File, clipboard, pin และ editor ใช้ pipeline เดียวกัน. True HDR export และ wide-gamut ICC เป็นงานประเมินใน C |

ใช้ OS capture indicators ตาม platform policy และยืนยัน HDR, rotation และ packaged OCR บนเครื่องจริงใน feasibility. [WGC](https://learn.microsoft.com/en-us/windows/uwp/audio-video-camera/screen-capture) · [WGC HWND interop](https://learn.microsoft.com/en-us/windows/win32/api/windows.graphics.capture.interop/nf-windows-graphics-capture-interop-igraphicscaptureiteminterop-createforwindow) · [Capture border](https://learn.microsoft.com/en-us/uwp/api/windows.graphics.capture.graphicscapturesession.isborderrequired) · [DXGI Desktop Duplication](https://learn.microsoft.com/en-us/windows/win32/direct3ddxgi/desktop-dup-api) · [Windows OCR และ package identity](https://learn.microsoft.com/en-us/uwp/api/windows.media.ocr)

### แผนภาพ

| มุมมอง | สิ่งที่แสดง |
| --- | --- |
| [C4 L1 — Context](diagrams.html#c4-context) | ผู้ใช้, Shotwin, Windows desktop, แอปรับภาพ และขอบเขตการเขียนไฟล์ |
| [C4 L2 — Container](diagrams.html#c4-container) | executable ตัวเดียวและ LocalState |
| [C4 L3 — Component](diagrams.html#c4-components) | Shell, Capture, Scroll, Editor, Local OCR/QR, Output และ Settings |
| [C4 L4 — Code](diagrams.html#c4-code) | Capture coordinator, backend interface และ frame ownership |
| [C4 Deployment](diagrams.html#c4-deploy) | Windows device, interactive session, packaged process และ OS graphics |
| [UML](diagrams.html#uml-document) | Document class, capture/export sequences, capture state และ scroll stitching activity |

[C4 model](https://c4model.com/diagrams)

## Quality targets

วัดบน Windows 11 x64, laptop CPU 6 คอร์, RAM 16 GB, SSD และ integrated GPU. ใช้ release build แยก SDR/HDR, จำนวนจอและ DPI. วัด cold 20 รอบและ warm 100 รอบต่อ configuration รายงาน p50/p95 และ failure rate. Cold คือ process ยังไม่อยู่ใน RAM ส่วน warm คือ tray พร้อมรับ event. Capture latency ไม่นับเวลาที่ผู้ใช้เลือกพื้นที่หรือ delay ที่ตั้งเอง.

| ตัววัด | เกณฑ์เสนอ |
| --- | --- |
| Start → tray พร้อม | p95 ≤ 1,200 ms |
| Hotkey → region overlay ตอบสนอง | warm p95 ≤ 220 ms สำหรับ SDR 4K จอเดียว |
| ยืนยัน region → preview แสดงภาพ | warm p95 ≤ 250 ms สำหรับ SDR 4K |
| Copy → clipboard พร้อม paste | warm p95 ≤ 400 ms สำหรับ fixture ภาพถ่ายและ UI ขนาด 4K |
| Pan/zoom และลาก annotation | p95 frame time ≤ 20 ms บน SDR 4K |
| Resource | idle working set ≤ 75 MiB, CPU เฉลี่ย < 1% ของทั้งระบบใน 60 วินาที, peak private bytes ≤ 600 MiB ใน fixture scroll 1080×30,000 พร้อม editor หนึ่งเอกสาร |
| Correctness | crop และ measurement ตรง pixel, scroll fixtures ที่รับรองไม่มีแถวขาดหรือซ้ำ, กำหนด tolerance ของ color และ text rendering จาก golden tests |

## แผนส่งมอบ

| ช่วง | งานเมื่อเริ่ม Dev | เกณฑ์ผ่าน |
| --- | --- | --- |
| 0 — Feasibility | พิสูจน์ WGC HWND/HMONITOR, freeze overlay และ mixed DPI, self-exclusion, MSIX/OCR, HDR, clipboard | SDR 4K ผ่าน budget, target semantics ผ่าน matrix เบื้องต้น, packaged OCR ใช้ offline ได้, capture ยกเลิกและคืน resource ได้เมื่อจอเปลี่ยน |
| A — Core Preview | Shell → Capture → Preview/Editor → Output/Pin → MSIX และ accessibility | SW-01/02/04/05/10 ตาม scope A ผ่าน end-to-end, signed test package ติดตั้งและ upgrade พร้อม settings เดิม |
| B — Shottr workflows | Precision tools, OCR/QR, text-only actions, manual และ auto scroll | คีย์ลัดทั้งสี่เข้าคนละโหมดและทดสอบ end-to-end ผ่านก่อนออกรุ่นที่มี Shottr workflows. ผ่าน pixel/stitching corpus และ OCR ตาม availability. มี manual เมื่อ auto ใช้ไม่ได้ |
| C — Extended parity | Beautify, overlays, drag-out, combine, opt-in history | ผ่าน export fidelity, drag target matrix, retention และ RAM/IO budgets |
| D — Optional upload | ประเมิน S3-compatible provider และ Share interaction | ทบทวน endpoint trust, credential storage, lifecycle, consent และ deletion semantics ก่อนกำหนด release scope |

ให้ feasibility เป็นจุดตัดสินใจเรื่อง DXGI fallback, canvas accessibility, Thai OCR เมื่อภาษาไม่พร้อม และชนิดพื้นผิวที่รับรอง auto-scroll. หาก prototype ไม่ผ่านเกณฑ์ให้ปรับแบบและวัดซ้ำก่อนเริ่ม A.

## สมมติฐาน

Windows 11 x64, MSIX, local-first, ลำดับส่งมอบ และตัวเลขเป้าหมายเป็นข้อเสนอเพื่อทบทวน การเทียบคู่แข่งอิงเอกสารสาธารณะ. งานรอบนี้ส่งมอบแบบออกแบบและแผนภาพเท่านั้น.
