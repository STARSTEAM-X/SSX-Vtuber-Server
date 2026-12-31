# SSX VTuber Server

ตัวกลางของหน้า Co-op ใน SSX VTuber ส่งต่อข้อความระหว่างคนในห้อง ข้อความถูกเข้ารหัสมาจากโปรแกรมแล้ว server จึงอ่านไม่ได้ และไม่เก็บอะไรลงดิสก์ นอกจากตัวเลขว่าเดือนนี้ส่งข้อมูลไปเท่าไร เมื่อเปิดใช้เพดาน

ใช้ได้สามทาง เปลี่ยนไปมาได้โดยใส่ที่อยู่คนละอันตอนสร้างห้อง เพื่อนไม่ต้องตั้งอะไร เพราะที่อยู่อยู่ในรหัสห้องแล้ว

| | Radmin VPN | Fly.io | Google Cloud |
|---|---|---|---|
| ที่อยู่ในโปรแกรม | `ws://26.x.x.x:8080` | `wss://ชื่อแอป.fly.dev` | `wss://` ตามด้วยโดเมนของคุณ หรือชื่อฟรีจาก sslip.io |
| ค่าใช้จ่าย | ไม่มี | หักจากเครดิตรายเดือน ต้องผูกบัตร | ราว 12 USD ต่อเดือน แม้ไม่มีคนใช้ ต้องผูกบัตร |
| ข้อมูลขาออกต่อเดือน | ไม่จำกัด | 45 GB | 180 GB |
| ต้องเปิดเครื่องทิ้งไว้ | ใช่ | ไม่ | ไม่ |
| เพื่อนต้องลงอะไรเพิ่ม | Radmin VPN | ไม่ต้อง | ไม่ต้อง |

## เปิดในเครื่อง ใช้ผ่าน Radmin VPN

1. ทุกคนเข้าเครือข่าย Radmin VPN เดียวกัน ดู IP ของตัวเองในหน้าต่าง Radmin (ขึ้นต้นด้วย 26)
2. ครั้งแรกครั้งเดียว เปิด PowerShell แบบ Administrator แล้วให้ Windows ยอมรับเฉพาะเครื่องในวง Radmin

   ```powershell
   New-NetFirewallRule -DisplayName "SSX VTuber Server (Radmin)" -Direction Inbound -Protocol TCP -LocalPort 8080 -RemoteAddress 26.0.0.0/8 -Action Allow
   ```

   ถ้า Windows ถามเองตอนเปิด server ครั้งแรก ให้กดยกเลิก ไม่อย่างนั้นจะเปิดกว้างกว่านี้ หรือสร้างกฎบล็อกที่ชนะกฎด้านบน ให้ลบกฎชื่อ `ssx-vtuber-server` ใน Windows Defender Firewall ถ้าเพื่อนต่อไม่ได้
3. ดับเบิลคลิก `build.bat` (ต้องมี Rust) จะได้ `dist\ssx-vtuber-server.exe` ทำครั้งเดียว หรือเมื่อโค้ดเปลี่ยน ไฟล์นี้คัดลอกไปเปิดเครื่องอื่นที่ไม่มี Rust ได้
4. ดับเบิลคลิก `ssx-vtuber-server.exe` แล้วพิมพ์คำผ่านสร้างห้องที่ตั้งเอง ถ้าตั้ง `CREATE_PASSWORD` ไว้แล้วจะไม่ถาม
5. สร้างห้องด้วยที่อยู่ `ws://<IP Radmin ของคุณ>:8080` ที่ server แสดงหลังเปิด (ถ้าไม่แสดง แปลว่ายังไม่ได้เปิด Radmin VPN) ห้ามใช้ `localhost` เพราะเพื่อนจะต่อไม่ได้

ปิด server ด้วย Ctrl+C

## วางบน Fly.io

ติดตั้งด้วย `winget install Fly-io.flyctl` เปิด PowerShell ใหม่ แล้วรันในโฟลเดอร์นี้ เปลี่ยน `ชื่อแอป` เป็นชื่อที่ไม่ซ้ำกับใคร

```powershell
flyctl auth login
flyctl apps create ชื่อแอป
$p = Read-Host "คำผ่านสร้างห้อง"; flyctl secrets set "CREATE_PASSWORD=$p" -a ชื่อแอป
flyctl deploy --ha=false -a ชื่อแอป
```

สร้างห้องด้วย `wss://ชื่อแอป.fly.dev`

- **ต้องมี `--ha=false`** และห้ามเพิ่มจำนวนเครื่อง เพราะห้องอยู่ในหน่วยความจำ ถ้ามีสองเครื่อง เพื่อนอาจไปคนละเครื่องแล้วหาห้องไม่เจอ
- เครื่องหยุดเองเมื่อไม่มีใครอยู่ และเปิดเองเมื่อมีคนต่อเข้ามา การต่อครั้งแรกจึงอาจช้ากว่าปกติ
- `flyctl deploy` ใหม่ตัดทุกคนออกชั่วครู่ แล้วโปรแกรมต่อเอง

### ไม่ให้เกิน 5 USD ต่อเดือน

Fly.io ไม่มีปุ่มจำกัดยอด Spend Alert แค่ส่งอีเมล เพดานจึงอยู่ใน server: ส่งครบ `MOST_GB` แล้วตัดทุกคนออก และไม่รับใครจนขึ้นเดือนใหม่ (UTC) โปรแกรมจะบอกว่าใช้ครบโควตา

| ค่าใช้จ่ายสูงสุด (ราคาธันวาคม 2026 ก่อนภาษี) | USD |
|---|---|
| เครื่อง 256 MB ที่สิงคโปร์ เปิดทั้งเดือน | 2.83 |
| ดิสก์ 1 GB เก็บตัวนับ | 0.15 |
| ข้อมูลขาออก 45 GB | 1.80 |
| รวม | 4.78 |

ตัวเลขนี้นับเฉพาะแอปนี้ และใช้ได้ตราบที่ Fly.io ไม่ขึ้นราคา ห้ามเพิ่มเครื่อง ดิสก์ หรือขนาดเครื่องโดยไม่คำนวณใหม่ ถ้าจะหยุดทันทีใช้ `flyctl scale count 0 -a ชื่อแอป`

## วางบน Google Cloud

ได้ VM `e2-micro` ที่สิงคโปร์ เปิดตลอดเวลา มี Caddy ทำ `wss://` ให้ ต้องมี [Google Cloud CLI](https://cloud.google.com/sdk/docs/install), Docker Desktop ที่เปิดอยู่ และ[บัญชีชำระเงิน](https://console.cloud.google.com/billing)

ทุกขั้นรันใน PowerShell หน้าต่างเดียวกัน ในโฟลเดอร์นี้

1. สร้าง project เปลี่ยน `ชื่อโปรเจกต์` เป็นชื่อที่ไม่ซ้ำกับใคร และ `รหัสบัญชี` เป็น `ACCOUNT_ID` ที่คำสั่ง `billing accounts list` แสดง

   ```powershell
   gcloud auth login
   gcloud billing accounts list
   $id = "ชื่อโปรเจกต์"
   gcloud projects create $id
   gcloud billing projects link $id --billing-account=รหัสบัญชี
   gcloud services enable compute.googleapis.com --project=$id
   ```

2. สร้าง IP คงที่ เปิดพอร์ต 80 กับ 443 แล้วสร้าง VM **เริ่มคิดเงินตั้งแต่ขั้นนี้**

   ```powershell
   gcloud compute addresses create ssx-vtuber-ip --project=$id --region=asia-southeast1 --network-tier=STANDARD
   $ip = gcloud compute addresses describe ssx-vtuber-ip --project=$id --region=asia-southeast1 --format="value(address)"
   gcloud compute firewall-rules create ssx-vtuber-web --project=$id --allow="tcp:80,tcp:443" --target-tags=ssx-vtuber
   gcloud compute instances create ssx-vtuber --project=$id --zone=asia-southeast1-b --machine-type=e2-micro --image-family=debian-12 --image-project=debian-cloud --boot-disk-size=10GB --boot-disk-type=pd-standard --network-tier=STANDARD --address=$ip --tags=ssx-vtuber --no-service-account --no-scopes
   ```

3. เลือกที่อยู่ ชื่อฟรีจาก sslip.io ใช้ได้ทันที

   ```powershell
   $name = $ip.Replace(".", "-") + ".sslip.io"
   ```

   ถ้ามีโดเมน ให้เพิ่ม A record ชี้มาที่ `$ip` ก่อน (ถ้าใช้ Cloudflare เลือก **DNS only**) แล้วใช้ `$name = "โดเมนของคุณ"` แทน

4. สร้าง server สำหรับ Linux แล้วติดตั้งบน VM

   ```powershell
   docker build -t ssx-vtuber-server .
   $c = docker create ssx-vtuber-server
   New-Item -ItemType Directory -Force dist | Out-Null
   docker cp "${c}:/usr/local/bin/ssx-vtuber-server" dist/ssx-vtuber-server
   docker rm $c
   gcloud compute scp dist/ssx-vtuber-server google-cloud.sh ssx-vtuber:/tmp/ --project=$id --zone=asia-southeast1-b
   gcloud compute ssh ssx-vtuber --project=$id --zone=asia-southeast1-b --command="sudo bash /tmp/google-cloud.sh $name"
   ```

   ถ้าต่อ SSH ไม่ได้ทันทีหลังสร้าง VM ให้รอสักครู่แล้วลองใหม่ ถ้าติดตั้งสำเร็จ จะขึ้น `active` สองบรรทัด

5. ตั้งคำผ่านสร้างห้อง ก่อนตั้งจะเป็นค่าสุ่ม เข้า VM ก่อน

   ```powershell
   gcloud compute ssh ssx-vtuber --project=$id --zone=asia-southeast1-b
   ```

   แล้วพิมพ์ `sudo ssx-password` ใส่คำผ่านสองครั้ง (ตัวอักษรไม่ขึ้นบนจอ) เมื่อขึ้น `Changed.` พิมพ์ `exit`

สร้างห้องด้วย `wss://` ตามด้วยชื่อใน `$name`

- **อัปเดต server หรือเปลี่ยนโดเมน** ตั้ง `$id` กับ `$name` แล้วทำขั้นที่ 4 ใหม่ คำผ่านเดิมยังอยู่ ถ้าอยากให้ใช้ได้หลายชื่อ ใส่ใน `$name` โดยเว้นวรรคคั่น ชื่อที่ไม่ได้ใส่จะเลิกใช้ได้ รวมถึงรหัสห้องที่ใช้ชื่อนั้น
- อัปเดตหรือเปลี่ยนคำผ่านตัดทุกคนออกชั่วครู่
- ห้ามเพิ่มจำนวนเครื่อง เพราะห้องอยู่ในหน่วยความจำ

### ค่าใช้จ่าย

| ต่อเดือน (ราคาโดยประมาณ ธันวาคม 2026 ก่อนภาษี) | USD |
|---|---|
| เครื่อง `e2-micro` ที่สิงคโปร์ | 7.5 |
| IP คงที่ | 3.65 |
| ดิสก์ 10 GB | 0.5 |
| ข้อมูลขาออก 180 GB (ฟรี 200 GB แรกของ Standard Tier) | 0 |
| รวม | ราว 12 |

server หยุดส่งเมื่อครบ 180 GB จนขึ้นเดือนใหม่ (UTC) เพดานนี้คุมเฉพาะข้อมูล ไม่คุมค่าเครื่องกับ IP และ Budget Alert ของ Google แค่ส่งอีเมล ไม่ได้หยุดคิดเงิน ปิด VM แล้วยังเสียค่า IP กับดิสก์ ถ้าเลิกใช้ให้ลบทั้ง project ด้วย `gcloud projects delete $id`

## ตัวแปร

| ตัวแปร | ความหมาย |
|---|---|
| `CREATE_PASSWORD` | คำผ่านสำหรับคนสร้างห้อง ต้องตั้ง คนที่เข้าห้องไม่ต้องใช้ |
| `PORT` | พอร์ต ปกติ 8080 |
| `MOST_GB`, `USAGE_FILE` | เพดานข้อมูลขาออกต่อเดือนเป็น GB และไฟล์ที่จำยอดไว้ ต้องตั้งคู่กัน ถ้าไม่ตั้งไม่มีเพดาน |

server ไม่ทำ TLS เอง บน Fly.io ทาง Fly ทำให้ บน Google Cloud ใช้ Caddy ส่วน `ws://` โปรแกรมรับเฉพาะในเครื่อง วงแลน และ Radmin VPN

ไม่จำกัดคนต่อห้อง แต่รวมทุกห้องได้ 64 การเชื่อมต่อ และ 1 MB ต่อข้อความ โปรแกรมแสดงเพื่อนได้ 8 คน ห้องหนึ่งจึงควรไม่เกิน 9 คน ปริมาณข้อมูลหลักคือโมเดล ซึ่งส่งใหม่ให้แต่ละคนทุกครั้งที่เข้าห้อง (SSX-NEW ราว 27 MB, Midnight ราว 90–175 MB)
