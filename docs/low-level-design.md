# Shotwin — Low-Level Design

> Historical design baseline. See the [README](../README.md) and [development guide](development.md) for current behavior and supported capture modes.
>
> เอกสารนี้เก็บแบบเดิม อ่าน [README](../README.md) และ [คู่มือพัฒนา](development.md) สำหรับพฤติกรรมและโหมดที่รองรับในรุ่นปัจจุบัน

[Product and Architecture Design](design.md) · [C4 and UML](diagrams.html) · [Current implementation](development.md)

The approved live selection UX supersedes the frozen-first Region path in the architecture baseline. Region and Window select directly on the desktop. Capture starts after confirmation. Ctrl+C copies the active image and Ctrl+S writes Shotwin-yyyymmdd-hhmmss.png to the Windows Desktop known folder.

**ภาษาไทย** แบบ UX ล่าสุดให้ Region และ Window เลือกบนเดสก์ท็อปก่อนจับภาพ Ctrl+C คัดลอกภาพ และ Ctrl+S บันทึก Shotwin-yyyymmdd-hhmmss.png ลง Desktop ตามตำแหน่งที่ Windows รายงาน

## Runtime contracts

The desktop process owns its HWNDs on the UI thread. Capture uses a serialized GPU worker for device context, frame pool and teardown. Frame callbacks schedule work and never mutate UI state. Capture and recognition each have one active job. Export has one active job per document. Rust owns image assets through immutable references. The shell calls use cases and adapters implement the platform contracts.

| Contract | Core state and ownership |
| --- | --- |
| CaptureRequest | Session ID, mode, delay, cursor policy, destination and source |
| CaptureTarget | Monitor identity, window identity and epoch, or desktop region and topology version |
| ICaptureBackend | probe, begin, nextFrame with deadline, idempotent close |
| FrameLease | Size, format, color space, QPC timestamp, transforms, device generation and GPU resource lifetime |
| ImageAsset | Immutable tiles, dimensions, profile, alpha mode and source metadata |
| DocumentSnapshot | Revision, image asset, crop, ordered raster operations and annotations, presentation |
| RecognitionRequest | Revision, region, locale, recognition kind and cancellation |
| ExportRequest | Immutable snapshot, format, intent, destination and privacy policy |

## Capture and coordinates

Register four stable HotkeyAction IDs with no-repeat behavior. On conflicts, preserve the affected binding and keep the tray command available. Rebind by acquiring the new chord first, committing settings, then releasing the old chord. Maintain per-monitor DPI awareness. Store signed physical desktop pixels, monitor-local pixels, image pixels and UI DIPs separately. Represent rectangles as half-open and round only at commit.

Freeze monitor pixels for Region before showing per-monitor overlays. For cross-monitor capture, validate topology generation and frame skew, composite intersections, and preserve transparent gaps for PNG. Capture Screen from the display under the pointer. Confirm Window identity and capture the HWND surface through WGC. Use a live, single-monitor viewport for Scrolling Area. A secure desktop or policy denial terminates capture. Invalidate stale callbacks by session and generation, and release resources on every terminal path.

## Editor, pixels and recognition

Apply source raster operations, crop and vector annotations, presentation effects, then opaque redaction masks. Flatten output against a fixed revision. Preview and export share the rendering rules. Store edits as revisioned operations, limit undo storage, and commit one action per gesture. Pixel tools operate in image coordinates. Test text layout with Thai and bidirectional fixtures.

Run OCR locally on a packaged app. Resolve installed languages and show an actionable error if the selected language is missing. Tile oversized input below the provider limit with overlap, map word boxes back to the document, and discard stale revisions. Recognition only sees the final redaction masks where present. Treat QR text as displayable output and require an explicit action to open a permitted URL.

## Scrolling algorithm

Sample stable frames of the selected viewport. Calculate row signatures across textured bands, find candidate vertical shifts and refine on overlapping full-resolution pixels. Require a minimum overlap, corroboration across bands and separation from the runner-up before appending. Detect and mask stationary UI. Preserve a single header and footer where the bounds are verifiable. Pause when content is ambiguous and let the user recover overlap, finish the accepted rows, or cancel.

Auto-scroll is optional and starts only on a confirmed target. Prefer a verified UI Automation scroll provider. Limit wheel input to the foreground target under the pointer and stop on focus, geometry or session changes. Respect Windows integrity boundaries. Enforce time, frame, pixel and spool quotas. Dispose of image buffers and spool files on terminal outcomes.

## Output and verification

Encode flattened PNG or JPEG from an immutable revision. Publish a completed sibling temp file to avoid exposing partially encoded content. Prepare clipboard payloads before opening the clipboard, set history/cloud privacy flags first, and distinguish complete and partial format publication. Keep settings in versioned JSON and track ownership of temporary files. Record timing and error categories locally while excluding image pixels, OCR text and sensitive metadata.

Verify mixed-DPI and display changes, window occlusion, denied capture, all shortcuts, crop bounds, renderer and redaction goldens, OCR languages, stitch offsets and ambiguous rows, clipboard contention, aborted file writes, cancel and resource cleanup. The Thai section contains detailed thresholds, failure codes and per-mode acceptance fixtures.

---
# Shotwin — Low-Level Design

[Product & Architecture Design](design.md) · [C4 และ UML](diagrams.html)

## 1. Runtime และ boundaries

| Module | Responsibility | Thread และ ownership |
| --- | --- | --- |
| Shell | Tray, WM_HOTKEY, onboarding, overlays, preview, editor/pin windows | UI STA เป็นเจ้าของ HWND และ mutable interaction state |
| Capture | Capability probe, target selection, WGC/DXGI, desktop geometry | GPU worker แบบ serialized เป็นเจ้าของ D3D11 immediate context, frame pool, staging และ teardown. Event callback ส่งเฉพาะสัญญาณข้าม thread |
| Scroll | Viewport session, input control, frame settling, stitch | CPU worker สำหรับ scoring/tiles, GPU worker สำหรับ readback, UI สำหรับ progress |
| Editor | Document revision, commands, hit-testing, renderer graph | Commands commit บน UI STA. GPU worker render จาก immutable snapshot. Render result ติด revision ID เพื่อทิ้ง frame เก่า |
| Recognition | OCR, QR และ text bounds | CPU queue จำกัดหนึ่ง recognition job. coalesce และ discard stale result ตาม revision |
| Output | Flatten plans, WIC encode, pin snapshot, file/clipboard | Worker ทำ WIC/IO. STA publish clipboard/pin เมื่อเตรียม payload ครบ |
| Settings | Default values, schema migration, shortcut state | UI เจ้าของ settings snapshot. IO serialize/replace ตามลำดับ generation |

เริ่ม process เดียวต่อ interactive user session ด้วย per-user/session named mutex. การเปิดซ้ำแจ้ง instance เดิมให้แสดง Settings ผ่าน local activation ที่จำกัด user เดียว. ตรวจ session lock, suspend, display change และ Explorer restart. Lock/suspend ยกเลิก capture, ซ่อน preview/pin ระหว่าง lock และคืนเฉพาะหน้าต่างที่ควรเห็นเมื่อ unlock. Restore tray icon หลัง Explorer กลับมา. Exit ยกเลิก worker jobs แล้วคืน resources ก่อน shutdown. ไม่มี network service ใน A–C.

Dependency direction คือ Shell → use cases → domain contracts. Win32, DirectX, WIC และ OCR adapters implement contracts. Core geometry, commands และ stitch scoring รับข้อมูล plain structs สำหรับทดสอบด้วย fixture. ห้ามส่ง mutable GPU handles หรือ UI controls ข้าม ownership boundary. Job queue มี backpressure. Capture หนึ่ง session, recognition หนึ่ง job, export หนึ่ง job ต่อเอกสารและ worker pool จำกัดตามเครื่อง. Budget รวม RAM, GPU textures และ disk spool ตรวจด้วย checked 64-bit arithmetic ก่อน allocate.

## 2. Type และ operation contracts

ชื่อด้านล่างเป็น API contracts ภายในแบบออกแบบ. Result มี error code สำหรับ UX, retry policy และ platform status ที่บันทึกได้โดยไม่มีข้อมูลภาพ.

| Type / Operation | ข้อมูลและกฎ |
| --- | --- |
| CaptureRequest | sessionId, mode, delayMs, cursorPolicy, destination, requestSource. Scheduler resolve จอหรือ target หลัง delay. Repeat อ้าง topology fingerprint และ rect เดิม |
| CaptureTarget | tagged union Monitor(adapterLuid, outputKey), Window(hwnd, ownerPid, sessionEpoch), DesktopRegion(rect, topologyVersion). Live HWND ตรวจ identity และ viability ก่อน commit |
| ICaptureBackend | probe(target, policy) → Capability, begin(target, policy, token) → SessionHandle. BackendSession.nextFrame(deadline) → FrameLease. close() idempotent |
| FrameLease | dimensions, format, colorSpace, timestamp, outputToDesktop transform, deviceGeneration, owned GPU ref. Copy จาก frame pool texture ขณะ lease ใช้ได้ก่อนคืน frame. Document ถือเฉพาะ owned ImageAsset |
| CaptureCoordinator | start(request) → SessionId หรือ Busy. confirm(id, selection), cancel(id). complete(id, result) เข้าสู่ terminal ได้ครั้งเดียว |
| ImageAsset | imageId, size, tiles, colorProfile, alphaMode, originMetadata, optional coverage mask. Ref-counted และ immutable |
| DocumentSnapshot | docId, revision, source asset, cropRect, ordered raster ops, ordered annotations, presentation. Snapshot ใช้กับ render/export/pin |
| EditCommand | apply(snapshot) → nextSnapshot. commit ครั้งเดียวต่อ gesture. undo()/redo() กระทำผ่าน history cursor และคง revision แบบเพิ่มขึ้น |
| RecognitionRequest | snapshotRevision, imageRect, languageTag, kind, cancellation. RecognitionResult คืน blocks ใน document px พร้อม language และ reading order |
| ExportRequest | immutable snapshot, intent, PNG/JPEG, destination, JPEG matte, privacyPolicy. Result คืน success, failure หรือ partial clipboard publish ที่ระบุ format ที่สำเร็จ |

## 3. Capture และ coordinate model

HotkeyAction แยก Region, Window, Screen และ ScrollingArea เป็น dispatch ID ถาวร แต่ละ action ใช้ RegisterHotKey + MOD_NOREPEAT และรับ WM_HOTKEY บน Shell UI. Startup ลงทะเบียนราย action. คีย์ที่ชนปิดเฉพาะ action นั้นทางคีย์บอร์ดและ tray ยังใช้ได้. ตอนแก้ chord เดียว ให้ตรวจ in-app duplicates ก่อน แล้วลองลงทะเบียนด้วย ID ชั่วคราวก่อนปลดอันเก่า จากนั้น commit settings. ถ้าเขียน settings ล้มเหลวให้เก็บอันเก่าและปลด ID ชั่วคราว. ScrollingArea เข้าสู่ viewport selection แล้วเปิด live session โดยใช้ manual เป็นค่าเริ่มต้น. [RegisterHotKey](https://learn.microsoft.com/en-us/windows/desktop/api/winuser/nf-winuser-registerhotkey)

PMv2 manifest ก่อนสร้างหน้าต่าง. แยก desktop physical pixels, monitor-local pixels, window DIPs (เฉพาะ UI), image pixels และ editor view DIPs. Rect เป็น half-open [left,right) × [top,bottom) ใน desktop/image. Desktop ใช้ signed coordinates. แปลง pointer-to-image ผ่าน inverse transform และ round เมื่อ commit ตามกติกา floor จุดเริ่ม, ceil จุดสิ้นสุด. ทดสอบขอบ 1 px และ clamp กับ source. วาด pixel grid เมื่อ zoom ≥ 8×. Editor แปลง view DIP = (image px − crop origin) × zoom × 96 / windowDpi + pan. ที่ 100% หนึ่ง image pixel ตรงหนึ่ง physical pixel และ Zoom-anchor คง image point ใต้ cursor.

1. รับคำสั่งจาก hotkey/tray บน UI. Reject Busy ขณะ capture modal. Esc ยกเลิกเฉพาะ active session. Delay ตรวจ cancel และ lock ก่อน resolve target.
2. Region และ All Displays snapshot จอที่ active ตาม topology generation ก่อนวาด overlay. Frame ใช้ monotonic QPC domain. เป้าหมาย skew ≤ 50 ms ข้ามจอ ให้ลอง batch ใหม่ได้หนึ่งครั้งใน deadline. หากยังไม่ครบหรือ skew เกิน budget ให้ผู้ใช้ Retry หรือเลือกจอเดียว. Preview แสดง frozen frames เดียวกับ output เพื่อป้องกัน pixel เปลี่ยนระหว่าง drag.
3. สร้าง overlay ต่อ monitor จาก frozen tiles. ใช้ physical pointer และ visual overlay per-monitor DPI. Selection ข้ามจอคำนวณ intersection ทีละจอและ compositing ที่ relative origin. ช่องว่างระหว่างจอเป็น transparent สำหรับ PNG และใช้ JPEG matte เมื่อ format มี alpha ไม่ได้.
4. Current Display เลือกจอใต้ cursor ณ เวลาเริ่มจับ. Window mode ใช้ enumeration ของ top-level HWND ที่ visible, uncloaked, ไม่ minimized และกรอง Shotwin surfaces. ใช้กรอบ DWM เพื่อ highlight เท่านั้น พิกัด pixel output ยึด WGC content size. เมื่อยืนยัน window revalidate HWND/PID และจับ surface โดยตรง. Floating menu/tooltips ที่เป็น HWND แยกให้ใช้ delayed monitor/region. เก็บ alpha ที่ API รับรอง มิฉะนั้นระบุ opaque.
5. Hide/transient own UI ก่อน monitor snapshot และรอ frame ที่ใหม่กว่าการ hide ตาม timestamp validation. ตั้ง exclusion ให้ overlays, previews และ pins ที่นโยบายกำหนด ผ่าน top-level HWND และตรวจ return. ถ้า fallback รักษาเงื่อนไขนี้ไม่ได้ให้แสดง unavailable. WGC window เปิด cursor เฉพาะ policy ที่ผู้ใช้เลือก. DXGI ต้องผ่าน fixture detection/composition ของ pointer, rotation และ coordinate origin.
6. Capture worker copy texture ก่อนคืน lease และ normalize rotation/color. HDR ใช้ FP16 ถึง tone map และ encode ไป sRGB. ทำ tone mapping ก่อน composite monitor tiles. SDR path ระบุ premultiplied/straight alpha ใน adapter boundary. Frame size เปลี่ยนระหว่าง session ให้หยุด batch ที่ได้รับผลแล้ว reinitialize ตาม budget หนึ่งครั้งสำหรับ one-shot ก่อน interactive overlay. หากเกิดระหว่าง selection/scroll ให้หยุดด้วย topology/target change.
7. Publish asset ตาม destination. พื้นที่ last region อัปเดตหลัง success. Repeat ใช้ physical region เมื่อ fingerprint จอ ตำแหน่ง resolution และ scale ตรงกัน หากเปลี่ยนให้เปิด Region selection ใหม่. กรอง callback ที่ session/generation ไม่ตรง ปิด session และ overlay ในทุก terminal outcome.

Device lost หรือ DXGI_ERROR_ACCESS_LOST ให้ release เป็นชุดและ re-probe หนึ่งครั้งก่อน retry one-shot. Manual selection ต้องเริ่มใหม่เมื่อ generation เปลี่ยน. WGC fallback เป็นเส้นทางสำหรับ capability failure ที่อนุญาตเท่านั้น. เมื่อ secure desktop, policy denied หรือ OS-protected target ที่ตรวจยืนยันได้ให้หยุดทุก backend. ภาพดำเพียงอย่างเดียวไม่พอระบุว่าถูก block ให้แยกจาก signal ของระบบ. RDP/VM support แสดงตาม runtime probe และผล test matrix. [Windows High DPI](https://learn.microsoft.com/en-us/windows/win32/hidpi/high-dpi-desktop-application-development-on-windows) · [WGC](https://learn.microsoft.com/en-us/windows/uwp/audio-video-camera/screen-capture) · [DXGI](https://learn.microsoft.com/en-us/windows/win32/direct3ddxgi/desktop-dup-api) · [Window display affinity](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-setwindowdisplayaffinity)

### เกณฑ์ตรวจปุ่มลัดทั้งสี่โหมด

| HotkeyAction | Acceptance fixture |
| --- | --- |
| Region | กดคีย์ลัดแล้วเปลี่ยน window ใต้ overlay. ภาพที่ export ตรง snapshot ตอนเปิด overlay รวมทั้งกรอบที่ข้ามจอ |
| Window | เลือกหน้าต่างที่ถูกบังบางส่วนและยืนยันด้วย Enter. ได้ surface ของ target และ exclude หน้าต่างที่บัง. ถ้า target ปิดก่อน capture ให้คืน TargetGone |
| Screen | ย้าย cursor ระหว่างสองจอแล้วกดคีย์ลัด. ได้จอที่ cursor อยู่เมื่อเริ่ม capture โดยไม่แสดง selection overlay |
| ScrollingArea | กดคีย์ลัดแล้วเลือก viewport. ผู้ใช้ scroll เองก่อนกด Finish ได้. Auto เริ่มเมื่อกด Start Auto บน target ที่รับรอง |

ทดสอบ rebind ทีละ action, ใช้ action ผ่าน tray เมื่อ chord ชน, กด hotkey ซ้ำขณะ modal และตรวจว่า cancel ไม่เผยแพร่ภาพหรือเปลี่ยน Last Capture. ปุ่มลัดทั้งสี่ต้องผ่านเกณฑ์นี้ก่อนออกช่วง B.

## 4. Editor และ pixel operations

Document space ใช้พิกัด source. Crop เป็น viewport metadata จึงย้อนกลับได้. Annotation มี ID, kind, geometry, style, z-order และ optional text. เก็บ arrow เป็น endpoints, pen เป็น sampled points, step เป็น stable label ที่ assign เมื่อ commit (delete คงเลขเดิม), text เป็น content + font/style + box. ใช้ DirectWrite จัด glyph ไทยและ bidi. Hit-test จาก topmost ลงล่างโดยแปลง tolerance 6 DIP เป็น image px. Drag preview เป็น transient state. pointer up commit command เดียว, Esc คืน state เดิม. Undo/redo เก็บ edit snapshots ที่ share asset เดิม จำกัด 100 commands หรือ 32 MiB ของ metadata ต่อเอกสารตามที่ถึงก่อน. Edit ใหม่หลัง undo ตัด redo branch.

ลำดับ render คือ source → raster operations → crop/composite annotations ตาม z-order → presentation (C) → final solid redaction mask ในพิกัด output → encode. Raster operations สะสมตามลำดับและอ่านเฉพาะ source stack ด้านล่าง. Export ใช้ renderer เดียวกับ preview ที่ native output resolution. Text fitting, antialias, clipping และ alpha ใช้ render fixtures ตรวจ. Preview cache ใช้ key (docId, revision, deviceGeneration, tile). Tile เป้าหมาย 512×512. dirty rect รวมขอบ filter เช่น blur radius. render visible tiles ก่อน. Device reset rehydrate จาก asset ใน RAM หรือ spool. เกณฑ์เริ่มต้น 4 documents และ 8 pins. เมื่อเต็มแจ้งให้ปิดรายการและรักษาเอกสารเดิม.

- Ruler มี drag distance และ scan boundary ตามแนว X/Y จาก pixel ใต้ cursor. Scan เปรียบเทียบ linear RGB กับ seed color. เริ่มทดลอง threshold และ snap confidence จาก fixture. ถ้า texture/gradient ไม่มีขอบชัดให้แสดง manual ruler. Imprint สร้าง annotation เดียวพร้อม measured value ใน px.
- Loupe nearest-neighbor, color picker อ่าน SDR sRGB จาก raster stack ที่จุดภาพและคืน HEX/RGB. พื้นที่ alpha 0 แสดง Transparent. Copy color ใช้ clipboard text contract.
- Erase ใน B ใช้ solid fill จากค่าที่ผู้ใช้ยืนยัน หรือ median ของ ring ที่สม่ำเสมอ. ถ้า ring มี variance เกินเกณฑ์ให้เลือกสีเอง. Blur/pixelate แยกจากคำสั่ง Solid Redact.
- Solid Redact มี opaque final mask หลัง annotation/presentation เพื่อรักษาขอบเมื่อ export. Flatten ก่อนสร้าง payload ใด ๆ, ไม่รวม source metadata, nested image หรือ layer data. ถ้า OCR จาก snapshot ที่ redact แล้ว ให้ recognize raster ที่ apply mask แล้วและปฏิเสธ boxes ที่ชน mask. Undo และ original อยู่ใน edit RAM ตาม scope retention ของเอกสาร.

## 5. OCR และ QR

Windows.Media.Ocr เป็น adapter แบบ offline บน packaged app. อ่าน installed languages ตอนเริ่ม OCR. เลือกตาม user override → UI language → engine language ที่ผู้ใช้ยินยอม. หากภาษาไม่พร้อมให้แสดงภาษาและทางเลือกติดตั้งผ่าน Windows. เสนอ local OCR engine เพิ่มเติมเฉพาะหาก native Thai coverage ไม่ผ่าน corpus. Stage 0 ต้องวัดความพร้อมของ Thai language และ package identity แยกกัน.

ตัด selection แล้วห่อ tiles ให้ไม่เกิน MaxImageDimension. ใช้ overlap 64 px เป็นค่าเริ่มต้นและคืนพิกัดด้วย inverse transform หลัง scale/offset. Dedup word boxes ด้วย text + intersection, จัดลำดับตาม line geometry และ language. ให้ผู้ใช้ตรวจและคัดลอกทีละ block หรือทั้ง selection. OCR ติด revision และยกเลิกทางตรรกะเมื่อ document ถูกปิด/แก้แม้ provider คืนช้า. Text-only redaction preview ให้ปรับ bounding boxes และ commit solid masks. QR ใช้ local decoder ที่ผ่าน license review, decode preview text และ Copy เป็นค่าเริ่มต้น. Open link เป็น action แยกพร้อมแสดง URL และอนุญาต http/https. [Windows OCR](https://learn.microsoft.com/en-us/uwp/api/windows.media.ocr) · [MaxImageDimension](https://learn.microsoft.com/en-us/uwp/api/windows.media.ocr.ocrengine.maximagedimension)

## 6. Scroll capture และ stitching

Vertical viewport สี่เหลี่ยมคงที่บนจอเดียวใน B. Monitor WGC session เก็บ pixel ของ viewport ที่เห็นจริง. เก็บ target HWND และ viewport geometry. overlay control strip อยู่นอก ROI และ exclusion ตรวจได้. Manual ผู้ใช้ scroll เอง. Auto ใช้ UI Automation ScrollPattern เมื่อมี target provider ที่รับรองและกำหนด deadline. ใช้ wheel ผ่าน SendInput เฉพาะ action ที่ผู้ใช้เลือกและเมื่อหน้าต่าง foreground, cursor อยู่ใน ROI, pointer ลงบน target/child ที่ตรวจสอบได้, ไม่มี modifier ค้าง และ session ยังตรง. หยุด auto เมื่อ focus เปลี่ยน, ผู้ใช้ขยับออกจาก viewport, กด Pause/Esc หรือ window เคลื่อน. ห้ามเพิ่ม elevation เพื่อให้ automation สำเร็จ. [SendInput และ UIPI](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-sendinput)

1. Seed viewport แรกและคำนวณ texture signatures แบบ luma. ใช้ frames 2–3 เฟรมห่างกัน ≥ 50 ms เพื่อดู settle. เริ่ม timeout 700 ms ต่อ scroll action. ระหว่าง animation รอจนภาพนิ่งหรือ timeout.
2. หา content shift บนหลาย vertical bands (ตัด scrollbar และ planned static masks). ใช้ downsampled row signatures สร้าง candidates แล้ว refine ที่ full resolution ด้วย robust normalized error บน textured overlap. ยอมรับเมื่อ overlap ≥ max(64 px, 20% ของ viewport), หลาย bands เห็น shift ตรงกันใน tolerance 1 px และ best score ชนะ runner-up ตาม threshold จาก corpus. ห้ามเลือก shift จาก blank หรือ repeating rows เพียง band เดียว.
3. Sticky header/footer เป็น stationary bands ที่สอดคล้องหลาย transitions. เก็บ header หนึ่งครั้งจาก seed และ footer จาก accepted viewport สุดท้ายเมื่อยืนยันเท่านั้น. เมื่อยังแยกไม่ได้ ให้ผู้ใช้ปรับ ROI หรือ manual. ตัด seam ใน overlap จากแถว error ต่ำที่ไม่มีชิ้น UI คงที่. Append เฉพาะ new rows ที่ accepted และ discard intermediates. ชดเชย reverse scroll โดยเทียบกับ tail ที่ commit แล้วและไม่ append เมื่อกลับขึ้น.
4. Auto ใช้ overlap ที่วัดได้ปรับ step. Low confidence ให้รอ settle หรือใช้ step เล็กลงในการทดลองที่ recovery ยืนยันได้. ถ้า scroll กระโดดจนไม่มี overlap ให้กลับตำแหน่งที่ match ได้ด้วย manual หรือ provider ที่ตรวจตำแหน่งได้ก่อน append. UI แสดง Pause, Finish, Cancel และ partial banner. Esc เทียบ Cancel และ discard spool. Finish คืนเฉพาะ accepted rows.
5. ครบเมื่อ UIA ยืนยันถึงปลาย หรือ repeated no-progress สองครั้งใน auto ขณะที่ target ยัง match. เมื่อยืนยันปลายไม่ได้ ให้แสดง partial/finish reason. Manual ใช้ Finish. หยุดที่ 90 s, 150 viewports, 30,000 px, 128 MP หรือ spool quota 512 MiB แล้วแต่ถึงก่อน. รองรับ partial result ที่มีภาพอย่างน้อย seed frame. ใช้ tile spool เขียนทีละส่วนและ reader แบบ bounded สำหรับ WIC rows. Cleanup ทุก terminal และ startup scavenger ลบเฉพาะ stale spool ของแอป.

## 7. Output, local storage และความเป็นส่วนตัว

- **Export:** Freeze revision ก่อน encode. PNG รองรับ alpha, JPEG มี matte และ quality เริ่ม 90. WIC เขียน sibling temp ในปลายทางแล้วปิด stream ก่อน publish. เมื่อ Save As พบไฟล์เดิม ใช้ explicit overwrite consent และ replace ใน volume เดียวถ้ารองรับ ตรวจ path collision อีกครั้งตอน publish. รายงาน error เมื่อ permission/disk/full/network volume ไม่รับประกัน replace และลบ temp ที่ Shotwin สร้าง. Cancel ก่อน publish คืนผลยกเลิก. เมื่อ publish เริ่มไปแล้วให้รายงานผลจริง.
- **Clipboard:** เตรียม PNG และ CF_DIBV5 และ memory handles บน worker ก่อนเปิด clipboard บน STA. OCR ใช้ CF_UNICODETEXT. Retry open แบบ timer-driven 20/40/80 ms เมื่อ busy. Set privacy formats ก่อน payload. หาก privacy flag publish ไม่สำเร็จให้ abort ก่อนเขียนภาพ/ข้อความ. หลัง EmptyClipboard แล้ว OS อาจรับเฉพาะบางรูปแบบ ให้รายงาน partial result และรักษาอันที่ publish ได้. CloseClipboard เสมอ และ transfer ownership ตาม Win32. ค่าเริ่มต้นไม่รวม clipboard history หรือ cloud sync ด้วย OS exclusion format. App ปลายทางยังใช้ภาพที่ผู้ใช้ paste ได้. [Windows Clipboard Formats](https://learn.microsoft.com/en-gb/windows/win32/dataxchg/clipboard-formats)
- **Pin:** ใช้ flattened snapshot และ ref-counted image asset. ตำแหน่งเริ่มต้นปรับเข้าจอที่ใกล้ที่สุดบน monitor change. ปิด pin แล้ว release RAM ถ้าไม่มี owner อื่น. Pin ใน A/B สิ้นสุดเมื่อออกจากโปรแกรม.
- **LocalState/settings.json:** schemaVersion, hotkeys, captureDestination, captureCursor, clipboardPrivacy, uiLocale, ocrLocale, startupPreference, lastSaveDirectory. เขียน temp+replace, serialize generation ต่อ process. Migration แบบ forward และ backup ก่อน replace. หาก JSON เสีย ให้รักษาไฟล์ไว้เพื่อกู้และโหลด defaults พร้อมแจ้ง. หาก version สูงกว่าที่รองรับ ให้เปิด settings แบบอ่านอย่างเดียวพร้อมแจ้ง. เก็บ last region และ last asset ใน RAM ใน A/B.
- **LocalState/Spool:** ใช้เฉพาะงานยาวที่เกิน RAM threshold. per-job directory ชื่อสุ่มภายใต้ package LocalState, restricted user access, quota และอายุข้าม crash สูงสุดจน startup cleanup ครั้งถัดไป. UI แจ้งก่อน scroll ครั้งแรกและให้ปิด disk spool โดยลดขนาดงาน. ตรวจ canonical path และ reparse points ของ directory ที่ cleanup. C จึงเพิ่ม drag temp และ history store พร้อม retention และ Clear History.
- **Diagnostics:** event type, stage duration, error category, backend, size buckets และ build/OS bucket ใน local ring buffer. ตัดภาพ OCR result, full file path, HWND titles และ secrets ออกจาก log. ไม่มี account หรือ telemetry upload ใน A–C. กำหนด PDB/symbol access และ crash dump policy ก่อน shipping เพื่อเลี่ยงการเก็บ screenshot buffers โดยปริยาย.

## 8. Error model และ acceptance tests

| Error | UX และ recovery |
| --- | --- |
| Busy / Cancelled | Busy แสดงสถานะ session เดิม. Cancel คืน overlay, input และ resources โดยไม่เปลี่ยน Last Capture |
| TargetGone / TopologyChanged | ซ่อน overlay และให้เลือก target ใหม่. scroll เสนอ accepted rows เมื่อยังปลอดภัยที่จะส่งออก |
| CaptureDenied / BackendUnavailable | อธิบาย capability ที่ตรวจได้. เสนอ target หรือ capture mode ที่ระบบอนุญาต |
| DeviceLost / FrameTimeout | จำกัด retry ตาม capture phase. เกิน budget ให้แจ้งและคืนทรัพยากร |
| OcrLanguageUnavailable | แสดงภาษาที่พร้อมและเส้นทาง Windows language settings. QR คงเป็น action อิสระ |
| LowConfidence / LimitReached | เปิด partial preview พร้อมเหตุผลและปุ่ม Finish/Retry หรือ Resume เมื่อมี overlap |
| ClipboardBusy / ClipboardPartial | ระบุ Copy ล้มเหลวหรือ format ที่มีจริงและให้กด Copy ใหม่ |
| DiskFull / ExportPublishFailed | รักษา edit revision และให้เลือกปลายทางใหม่. ห้ามรายงาน Save สำเร็จก่อน publish |

| กลุ่ม | เกณฑ์ตรวจ |
| --- | --- |
| SW-01 · Capture | Test matrix จอเดียว/สองจอ, negative origin, 100/125/150/200%, จอตั้ง/นอน, HDR+SDR, จอตัดระหว่าง overlay, physical pixel border, window occluded/minimized, RDP/VM และ OS denial. PNG เทียบ pixel oracle ใน SDR |
| SW-02/04/05 · Editor/Output/Pin | Golden images สำหรับ พิกัด crop หลัง normalize rotation ของ monitor, undo/redo, text ภาษาไทย, transparency, blur tile boundaries, opaque redact และ JPEG matte. Paste ใน Paint, Office และ browser input ที่รองรับ. Simulate clipboard contention/disk full และ test pin DPI/unplug |
| SW-03/06 · Precision/Recognition | Fixture 1–2 px, alpha ช่องว่าง, gradients, ruler/no-edge, OCR en/th corpus และ multilingual content, reading order, long image overlap, stale result และ QR URL ที่ไม่ใช่ http/https |
| SW-07 · Stitch | Chromium/Edge, Firefox, Office/PDF, Explorer, Electron และ custom-rendered app. ทดสอบ manual/auto แยกกัน. Synthetic scroll viewport มี known offsets, sticky, duplicate rows, overscroll และ animation. รับรองเฉพาะพื้นผิวที่ผ่าน geometry bounds และ seam correctness |
| SW-10 · Platform | Keyboard-only และ Narrator, text scale/high contrast, restart Explorer, suspend/lock, duplicate activation, hotkey conflict, independent dispatch และ rebinding ทั้งสี่โหมด, upgrade/uninstall และ restore settings จาก backup |
| Cross-cutting | Stress capture/cancel ต่อเนื่อง 200 รอบ, device loss ระหว่าง render, close ระหว่าง OCR, simultaneous click Save/Copy, process termination ระหว่าง write, spool cleanup, ตรวจ private bytes และไม่มี network traffic ใน A–C |

Acceptance thresholds ทั้งหมดเป็นเป้าหมายออกแบบ. ทดสอบ feasibility ก่อนล็อกตัวเลข latency, working set, HDR tolerance, OCR accuracy และรายชื่อแอปที่รับรอง auto-scroll.
