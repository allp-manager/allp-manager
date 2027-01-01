# Allp

<p align="center">
  <strong>یک CLI شفاف برای تمام Package Managerهایی که همین حالا روی سیستم شما هستند.</strong>
</p>

<p align="center">
  <a href="README.fa.md">فارسی</a> ·
  <a href="README.md">English</a> ·
  <a href="wiki/Home.fa.md">ویکی فارسی</a> ·
  <a href="wiki/Home.md">English Wiki</a>
</p>

<p align="center">
  <img alt="نسخه 0.6.13" src="https://img.shields.io/badge/version-0.6.13-7c3aed">
  <img alt="آلفای عمومی" src="https://img.shields.io/badge/status-public%20alpha-f59e0b">
  <img alt="Rust 1.85+" src="https://img.shields.io/badge/rust-1.85%2B-dea584">
  <a href="LICENSE"><img alt="مجوز MIT" src="https://img.shields.io/badge/license-MIT-22c55e"></a>
</p>

Allp مدیرهای بستهٔ سیستم را پیدا می‌کند. مشخص کنید کجا جست‌وجو کند، کارهای دلخواهتان را تیک بزنید و پیش از تأیید، دستورها و سطح دسترسی لازم را ببینید.

[دانلود **0.6.13**](https://github.com/allp-manager/allp-manager/releases/tag/v0.6.13) · [نصب](#نصب-و-ساخت) · [راهنمای تصویری](docs/TERMINAL_GUIDE.fa.md) · [تغییرات نسخه](release/RELEASE_NOTES_v0.6.13.md)

![پیش‌نمایش ارتقا با پنج عملیات انتخاب‌شده و تیک برداشته‌شدهٔ Flatpak کاربر](docs/assets/terminal/upgrade.png)

دستور `allp upgrade --scope apps --dry-run` را امتحان کنید. در تصویر، ارتقای Flatpak کاربر خاموش است و ارتقای سیستمی همچنان انتخاب شده. با **Space** تیک را عوض کنید و با **Enter** دستورها را ببینید. در این حالت هیچ بسته‌ای تغییر نمی‌کند.

منوها در ترمینال تعاملی کاربر عادی با **Node.js 18 یا جدیدتر** فعال می‌شوند. نیازی به نصب پکیج از npm ندارید. برای دیدن پرسش‌های کلاسیک از `--no-tui` استفاده کنید. نوار پیشرفت بدون Node.js هم کار می‌کند.

## از اینجا شروع کنید

| هدف شما | مسیر پیشنهادی |
|---|---|
| دنبال‌کردن جریان کامل استفاده روزمره | [راهنمای عملی استفاده](wiki/Usage-Guide.fa.md) |
| نصب Allp و اجرای اولین فرمان‌ها | [نصب و شروع سریع](#نصب-و-ساخت) |
| یادگیری تمام فرمان‌ها همراه مثال | [مرجع فرمان‌ها](wiki/Command-Reference.fa.md) |
| شناخت Package Managerهای پشتیبانی‌شده | [راهنمای Backendها](wiki/Backends.fa.md) |
| اتوماسیون امن با JSON | [اتوماسیون و JSON](wiki/Automation-and-JSON.fa.md) |
| درک معماری و مرزهای امنیتی | [معماری](wiki/Architecture.fa.md) · [امنیت](wiki/Security.fa.md) |
| توسعه یا مشارکت | [راهنمای توسعه](wiki/Development.fa.md) · [مشارکت](CONTRIBUTING.md) |
| حل یک مشکل | [عیب‌یابی](wiki/Troubleshooting.fa.md) |

[ویکی فارسی](wiki/Home.fa.md) و [ویکی انگلیسی](wiki/Home.md) مرکز مستندات
کاربردی و بلند پروژه هستند. فایل‌های `docs/` قراردادهای فنی مرجع برای توسعه‌دهندگان
باقی می‌مانند.

## چرا Allp وجود دارد

نرم افزار در لینوکس فقط در یک جا نیست: بخشی در مخزن های سیستم، بخشی در Flatpak یا Snap، بخشی در Homebrew، و بخشی در اکوسیستم های Python، Node و Rust/Cargo قرار دارد. Allp برای این منابع یک سطح فرمان واحد می سازد، اما Native Package Managerها را مخفی یا جایگزین نمی کند.

اصل های پروژه:

- Package Managerهای Native منبع حقیقت باقی می مانند.
- قبل از هر عملیات تغییردهنده، دستور Native دقیق نمایش داده می شود.
- اجرای مخفی با Shell pipeline انجام نمی شود.
- وقتی چند Source معنی دار وجود دارد، انتخاب Source صریح است.
- Backendها بر اساس Capability کار می کنند، نه حدس زدن رفتار.
- مدیریت privilege متمرکز است و فقط برای Child Process اعمال می شود.

## سیستم ها و Backendها

Allp توزیع‌ها و مدیرهای بستهٔ Linux، از جمله Bazzite، و محیط‌های macOS، Windows، WSL و Termux را تشخیص می‌دهد. در Windows از مخزن عمومی WinGet در Microsoft App Installer استفاده می‌کند. `allp search sharkdp.fd --from winget` در این مخزن جست‌وجو می‌کند و `allp upgrade --from winget --dry-run` پیش‌نمایش ارتقا را نشان می‌دهد.

| Source | وضعیت | Search | Install | Remove | Update | Upgrade | List | Info |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| APT | Stable alpha | بله | بله | بله | بله | بله | بله | بله |
| Pacman | Stable alpha | بله | بله | بله | خیر | بله | بله | بله |
| AUR با yay / paru | Experimental | بله | بله | بله | خیر | بله | بله | بله |
| DNF / DNF5 | Stable alpha | بله | بله | بله | بله | بله | بله | بله |
| مخزن عمومی WinGet | Windows | بله | بله | بله | بله | بله | بله | بله |
| مدیر بستهٔ Termux | Android Termux | بله | بله | بله | فقط APT | بله | بله | بله |
| rpm-ostree / Bazzite / Fedora Atomic | Experimental | بله | بله | بله | بله | بله | بله | بله |
| Flatpak | Stable alpha | بله | بله | بله | بله | بله | بله | بله |
| Snap | Stable alpha | بله | بله | بله | بله | بله | بله | بله |
| Zypper، APK، XBPS، Portage، eopkg، swupd | Experimental | بله | ترکیبی | ترکیبی | ترکیبی | ترکیبی | ترکیبی | ترکیبی |
| Homebrew / Linuxbrew | Experimental | بله | بله | بله | بله | بله | بله | بله |
| Python: PyPI با pip، pipx و uv | Experimental | بله | بله | بله | بله | بله | بله | بله |
| Node: npm registry با npm، pnpm و Yarn | Experimental | بله | بله | بله | بله | بله | بله | بله |
| Rust: crates.io با Cargo | Experimental | بله | بله | بله | خیر | اختیاری¹ | بله | بله |
| Go / Modules | آزمایشی · `main` | مسیر کامل | ابزار خط فرمان | خیر | خیر | خیر | خیر | ماژول |
| PHP / Composer | آزمایشی · `main` | بله | سراسری | سراسری | خیر | با انتخاب کاربر | وابستگی مستقیم | بله |

**پشتیبانی Go و PHP بعد از انتشار ۰٫۶٫۱۳ به شاخهٔ `main` اضافه شده.**
فایل‌های دانلودی ۰٫۶٫۱۳ این قابلیت‌ها را ندارند. [نمونه‌فرمان‌ها و پیش‌نیازها](#go-php-main) را ببینید.

¹ ارتقای binaryهای Cargo به subcommand اختیاری و community-maintained به نام `cargo-update` نیاز دارد؛ Allp در نگهداری host هیچ‌وقت dependencyهای پروژه یا `Cargo.lock` را بازنویسی نمی‌کند.

جزئیات بیشتر در [docs/CAPABILITY_MATRIX.md](docs/CAPABILITY_MATRIX.md) آمده است.

## نصب و ساخت

### نصب با APT روی Debian و Ubuntu

ابتدا [راهنمای افزودن مخزن و کلید امضا](https://allp-manager.github.io/apt/)
را یک‌بار انجام دهید. بعد نصب و به‌روزرسانی با APT انجام می‌شود:

```bash
sudo apt update
sudo apt install allp
```

مخزن Stable امضاشده برای `amd64` و `arm64` منتشر شده است. بستهٔ اولیهٔ
`0.6.5` به glibc 2.39 نیاز دارد؛ Ubuntu 24.04 و Debian 13 به بعد این شرط را
دارند. این مخزن متعلق به پروژهٔ Allp است و از مخازن رسمی توزیع‌ها جداست.

**⚠️ اگر Rust و Cargo ندارید، ابتدا آن‌ها را نصب کنید.** Git، Make و کامپایلر و لینکِر C هم لازم‌اند. از [راهنمای رسمی نصب Rust](https://www.rust-lang.org/tools/install) استفاده کنید، ترمینال را دوباره باز کنید و سپس بررسی کنید:

```bash
rustc --version
cargo --version
```

### نصب از سورس

```bash
git clone https://github.com/allp-manager/allp-manager.git
cd allp-manager
make install
```

دستور `make install` برنامه را می‌سازد و با `sudo` در `/usr/local/bin/allp` نصب می‌کند.

### نصب کاربری بدون sudo

برای نصب فقط برای کاربر خودتان، در همان پوشهٔ مخزن به‌جای `make install` این دستورها را اجرا کنید:

```bash
make install-user
export PATH="$HOME/.local/bin:$PATH"
allp --version
```

مقصد نصب `~/.local/bin/allp` است. دستور PATH بالا برای ترمینال فعلی است؛ برای ترمینال‌های بعدی هم این خط را در فایل تنظیمات Shell خود اضافه کنید.

### Termux در اندروید

در Android، Allp را با کاربر معمولی برنامهٔ Termux اجرا کنید. از آرشیو Android برای ARM64 یا x86-64 استفاده کنید، یا با `pkg install rust clang make git` ابزارهای ساخت را بگیرید و در پوشهٔ سورس `make install-termux` بزنید. نصب‌کنندهٔ ریلیز با `sh install-allp.sh` اجرا می‌شود و مسیر پیش‌فرض آن `$PREFIX/bin` است.

مدیر `termux` (با نام `--from pkg` هم قابل انتخاب است) جست‌وجو، فهرست، اطلاعات بسته، نصب، حذف و ارتقا را در محدودهٔ Termux با APT یا Pacman همان محیط انجام می‌دهد. Termux اجرای مدیر بسته با شناسهٔ مؤثر کاربر صفر را رد می‌کند. روی گوشی روت‌شده هم از شل روت خارج شوید و با کاربر عادی Termux ادامه دهید. برای پیش‌نمایش ارتقا `allp upgrade --from termux --dry-run` را بزنید.

### بررسی نصب

```bash
command -v allp
allp --version --verbose
make install-check
```

اگر کپی مستقل دیگری از PATH اجرا می‌شود، همان کپی موردنظر را صریحاً دوباره بسازید. کش فرمان Shell را در bash با `hash -r` و در zsh با `rehash` تازه کنید. کپی متعلق به پکیج‌منیجر باید از همان منبع به‌روز شود؛ `allp self-update` آن را بازنویسی نمی‌کند.

## شروع سریع

```bash
allp detect
allp drivers devices
allp drivers install --dry-run
allp search git
allp install git
allp install git --dry-run
allp install pycharm
allp install ripgrep --from cargo --dry-run
allp install htop --from bazzite --dry-run
allp update
allp upgrade
allp upgrade --allow-stale-metadata # فقط برای بازیابی صریح
allp update --scope dev
allp search git --json
```

### درایورهای اوبونتو

با `allp drivers devices` سخت‌افزار و وضعیت درایورها را ببینید. با `allp drivers list` بسته‌های قابل استفاده را بررسی کنید و با `allp drivers install --dry-run` برای نصب انتخابشان کنید. Allp از خروجی ابزار `ubuntu-drivers` اوبونتو استفاده می‌کند. اگر نام درایور را وارد کنید، مرحلهٔ انتخاب رد می‌شود.

![دو درایور پیشنهادی انتخاب شده‌اند و تیک گزینهٔ جایگزین خالی است](docs/assets/terminal/drivers.png)

*سخت‌افزار این نمونه شبیه‌سازی شده است.* بسته‌های تیک‌خورده وارد برنامهٔ نصب می‌شوند. گزارش، وضعیت PCI و USB و خطاهای قابل‌خواندن میان‌افزار را هم نشان می‌دهد. پیشنهادهای ثبت‌شده در گزارش کرنل به‌تنهایی برای انتخاب بسته کافی نیستند. نصب واقعی به دسترسی مدیر نیاز دارد.

### به‌روزرسانی بسته‌ها

دستور `update` فقط metadata مربوط به Backendها را تازه می کند و Packageهای Snap، Flatpak یا Homebrew را Upgrade نمی کند. دستور `upgrade` نرم افزارهای نصب شده را Upgrade می کند. اگر APT ابتدا به refresh شدن metadata نیاز داشته باشد، آن مرحله یک dependency اجباری است و شکست آن باعث Deferred شدن APT upgrade می شود. گزینه `--allow-stale-metadata` فقط یک override صریح است و رفتار پیش فرض نیست.

کشف Homebrew در detect، doctor و عملیات package از یک locator اعتبارسنجی شده مشترک استفاده می کند. این locator مسیر تنظیم شده، PATH، state اعتبارسنجی مجدد شده، مسیرهای قطعی کاربر اصلی و prefixهای رسمی Linux/macOS را بررسی می کند؛ بنابراین حذف Linuxbrew از PATH ریشه توسط sudo باعث ناپدید شدن نصب موجود نمی شود. برای refresh کردن metadata در Homebrew، Allp ابتدا `brew update-if-needed` را ترجیح می دهد. کشف و اجرای Upgrade با `HOMEBREW_NO_AUTO_UPDATE=1` و خروجی ساختاریافته `brew outdated --json=v2` انجام می شود؛ Upgrade خالی اجرا نمی شود و وضعیت outdated پس از اجرا دوباره بررسی می شود. probeها و عملیات Homebrew حتی هنگام اجرای Allp با sudo در context مالک اعتبارسنجی شده اجرا می شوند.

پیش از تغییر دادن Homebrew روی سیستمی که Allp با `sudo` اجرا می‌شود، locator
مشترک و مرز کاربر اصلی را اول بررسی کنید:

```bash
allp doctor homebrew --verbose --no-color
sudo allp doctor homebrew --verbose --no-color
sudo allp update --from homebrew --dry-run --skip-self-update --no-interactive --no-color -v
```

خروجی dry run باید owner و executable انتخاب‌شدهٔ Homebrew را نشان دهد. preview
برای خواندن انسان است؛ اجرای واقعی همچنان از مرز privilege اعتبارسنجی‌شده و
environment پاک‌سازی‌شدهٔ همان owner استفاده می‌کند. بعد از بررسی، refresh
واقعی metadata را فقط به‌صورت صریح اجرا کنید:

```bash
sudo allp update --from homebrew --yes --skip-self-update
```

جزئیات اعتبارسنجی و محدودیت‌های macOS/Linuxbrew در
[راهنمای Homebrew](docs/HOMEBREW_BACKEND.md) است.

Backend مربوط به Rust/Cargo فقط ابزارهای binary کاربر در crates.io را مدیریت
می‌کند. Search، install، remove، list و info از فرمان‌های native خود Cargo
استفاده می‌کنند. نگهداری host هیچ‌وقت `cargo add` یا `cargo update` اجرا
نمی‌کند؛ بنابراین manifest یا lockfile پروژه تغییر نمی‌کند. دستور `allp
upgrade --from cargo --target global` فقط در صورت وجود subcommand اختیاری
`cargo-update`، binaryهای نصب‌شده را ارتقا می‌دهد. عملیات Cargo هنگام اجرای
Allp با sudo در context کاربر اصلی اجرا می‌شود و هشدار compilation/build script
را پیش از اجرا نشان می‌دهد. جزئیات در
[راهنمای Rust/Cargo](docs/RUST_BACKEND.md) آمده است.

<a id="go-php-main"></a>

### ابزارهای Go و PHP در شاخهٔ main

شاخهٔ `main` را با `cargo build --locked --release` بسازید و در مثال‌های زیر
به‌جای `allp` از `./target/release/allp` استفاده کنید. اگر ابزار مربوطه در
`PATH` باشد، در بخش **Developer ecosystems** می‌توانید آن را تیک بزنید.

```bash
allp detect --verbose
allp install golang.org/x/tools/cmd/stringer --from go --dry-run
allp search php-cs-fixer --from composer
allp install friendsofphp/php-cs-fixer --from php --dry-run
allp list --from composer
allp upgrade --from composer --dry-run
```

- **Go** به فرمان `go` و مسیر کامل بسته نیاز دارد. Allp نسخهٔ ماژول را پیدا می‌کند
  و همان نسخه را در برنامهٔ نصب می‌گذارد. هنگام نصب، Go بررسی می‌کند که بسته
  قابل اجراست. فهرست، حذف و ارتقای ابزارهای Go فعلاً پشتیبانی نمی‌شوند.
- **PHP** به فرمان `composer` نیاز دارد. فهرست فقط وابستگی‌های مستقیم و سراسری
  کاربر را نشان می‌دهد. برای ارتقا، Composer یا هدف سراسری را انتخاب کنید.
  افزونه‌ها و اسکریپت‌ها غیرفعال‌اند و وابستگی‌های پروژه تغییر نمی‌کنند.

[راهنمای Go و Composer](docs/GO_AND_COMPOSER.md) نحوهٔ تعیین نسخه و نام‌های جایگزین را توضیح می‌دهد.

### Bazzite

در Bazzite، Allp عملیات host با DNF را غیرفعال می‌کند و برای package layering
و ارتقای transactional image از rpm-ostree استفاده می‌کند. `update` فرمان
`rpm-ostree refresh-md` و `upgrade` فرمان `rpm-ostree upgrade` را stage می‌کند؛
install/remove هم deployment جدیدی می‌سازند که معمولاً پس از reboot فعال
می‌شود. چون Bazzite layering را آخرین راه می‌داند، هر Plan ابتدا Homebrew،
Flatpak یا container را پیشنهاد می‌کند. جزئیات در
[راهنمای Bazzite](docs/BAZZITE_BACKEND.md) آمده است.

## پروفایل پکیج‌ها (Experimental)

![چهار بسته در پروفایل نمونهٔ dev انتخاب شده‌اند و تیک GIMP برداشته شده است](docs/assets/terminal/profile.png)

در این پروفایل نمونه، با برداشتن تیک GIMP بررسی پیش‌نیاز Flatpak هم حذف می‌شود. فایل ذخیره‌شده دست‌نخورده می‌ماند. با `allp profile list` پروفایل‌ها را مرور کنید و در `allp profile install dev --dry-run` به‌جای `dev` نام پروفایل خودتان را بگذارید.

پروفایل پکیج، شناسهٔ پکیج‌ها و Backend مالک آن‌ها را در یک فایل TOML نگه
می‌دارد. با آن می‌توان فهرست نرم‌افزارهای یک سیستم را بازبینی و export کرد و
روی یک سیستم سازگار، همان فهرست را دوباره از مسیر عادی search، plan و confirmation
در Allp نصب کرد.

```bash
allp profile save dev
allp profile verify dev
allp profile list
allp profile show dev
allp profile export dev dev.toml
allp profile import dev.toml
allp profile import dev.toml --name laptop-dev
allp profile install dev --dry-run
allp profile install dev
```

نمونهٔ فایل پروفایل:

```toml
version = 1
name = "rust-dev"

[[packages]]
backend = "apt"
package = "git"

[[packages]]
backend = "rust"
package = "ripgrep"

[[packages]]
backend = "flatpak"
package = "org.mozilla.firefox"
```

پروفایل Backend اصلی را حفظ می‌کند. برای تبدیل صریح بین Debian/Ubuntu، Arch و
Fedora از `allp profile convert dev --to arch` استفاده کنید. خروجی یک پروفایل
جدید و گزارش JSON برای تک‌تک بسته‌هاست؛ پروفایل مبدأ دست‌نخورده می‌ماند.
برای بررسی موجودبودن شناسه‌ها در مخازن مقصد، همان‌جا `--verify` را اضافه کنید.
موارد بدون معادل مطمئن در گزارش می‌مانند و تعدادشان داخل پروفایل خروجی هم
ثبت می‌شود. [راهنمای مهاجرت پروفایل](docs/PROFILE_MIGRATION.md) را ببینید.
Allp پیش از اولین نصب، در دسترس بودن تمام Backendهای لازم
را بررسی می‌کند و سپس پکیج‌ها را به‌ترتیب و با همان کنترل‌ها و تأییدهای `allp
install` نصب می‌کند. قبل از استفاده روی سیستم دیگر، پروفایل را با `show` یا
نسخهٔ exportشده بازبینی کنید.

در format نسخهٔ ۱، version ذخیره‌شده فقط نسخهٔ مشاهده‌شده هنگام inventory است
و pin محسوب نمی‌شود؛ هنگام نصب، نسخهٔ موجود در Backend انتخاب می‌شود. همچنین
`profile save` هر چیزی را که دستور list آن Backend نصب‌شده بداند ذخیره می‌کند؛
در APT، DNF و Pacman این فهرست می‌تواند dependencyهای سیستم را هم شامل شود.
بنابراین این قابلیت فعلاً برای سیستم‌های دارای Backendهای سازگار مناسب است و
یک lockfile عمومی cross-distribution نیست. دستور import نام داخل فایل TOML را
استفاده می‌کند، مگر اینکه با `--name` نام دیگری داده شود.

روی Arch، دستور `allp upgrade` ابتدا `pacman -Syu` و سپس فقط یکی از helperهای
AUR را اجرا می‌کند: اولویت با yay است و اگر نباشد paru، با دستور `-Sua` برای
بسته‌های AUR. با `--from yay` یا `--from paru` می‌توانید انتخاب کنید. شکست
Pacman باعث توقف مرحلهٔ AUR می‌شود؛ `--allow-stale-metadata` هم این وابستگی را
حذف نمی‌کند. تأیید و بازبینی PKGBUILD در helper فعال می‌ماند. بسته‌های foreign
حتی بدون helper در پروفایل ثبت می‌شوند؛ foreign لزوماً به معنی بستهٔ AUR نیست.
[راهنمای AUR](docs/AUR_BACKEND.md) و
[بسته‌بندی DEB/RPM و Homebrew](packaging/README.md) جزئیات را توضیح می‌دهند.

## داشبورد زندهٔ عملیات نگهداری

با `allp update --scope apps --skip-self-update --dry-run` برنامهٔ تازه‌سازی اطلاعات مخازن را ببینید. نوار بررسی تعداد مدیرهای بررسی‌شده را نشان می‌دهد. برای پیش‌نمایش ارتقای بسته‌های نصب‌شده از `allp upgrade --scope apps --dry-run` استفاده کنید. با `--verbose` جزئیات هر مورد را ببینید.

<details>
<summary>نمایش پیش‌نمایش تازه‌سازی اطلاعات APT و Homebrew</summary>

![انتخاب دو عملیات برای تازه‌سازی اطلاعات مخازن](docs/assets/terminal/update.png)

</details>

هنگام نصب یا حذف، اگر مدیر بسته درصد پیشرفت را اعلام کند، همان درصد روی نوار نمایش داده می‌شود. هنگام پرسش مدیر بسته، نوار کنار می‌رود.

هنگام اجرای واقعی و تعاملی آپدیت و ارتقا، نوار پیشرفت در پایین‌ترین ردیف ترمینال
قرار می‌گیرد و با تغییر اندازهٔ پنجره تنظیم می‌شود. ردیف بالای نوار درصد کلی،
نام مدیر بسته، کار جاری، شمارهٔ عملیات و زمان سپری‌شده را نشان می‌دهد.
گزارش‌ها بالای این دو ردیف حرکت می‌کنند. اگر مدیر بسته درصد اعلام نکند،
بخش متحرک نوار فعالیت را نشان می‌دهد و با تکمیل هر عملیات بخش پرشده جلو می‌رود.
اگر دسترسی مدیر لازم باشد، Allp پیش از نمایش نوار مجوز را بررسی می‌کند.

![گزارش Cargo بالای نوار پیشرفت ۶۴ درصدی Allp](docs/assets/terminal/progress.png)

*در این تصویر، خروجی Cargo شبیه‌سازی شده است.* نوار پایین ترمینال نام عملیات، زمان و میزان پیشرفت را نشان می‌دهد. برای پیش‌نمایش از `allp upgrade --from cargo --dry-run` استفاده کنید. گزینهٔ `--yes` داخل تصویر روی سیستم واقعی به معنی تأیید اجراست.

برای خروجی کلاسیک، یا زمانی که log آشنای قبلی را می‌خواهید، از این گزینه
استفاده کنید:

```bash
allp update --no-tui
allp upgrade --no-tui
```

در JSON، dry run، خروجی redirected/non-TTY، `TERM=dumb` و اجرای
`--no-interactive` نوار اجرای دستور فعال نمی‌شود. `--no-color` فقط رنگ را حذف
می‌کند و layout را نگه می‌دارد. داشبورد تنها observer مربوط به runner است و
argv Native برنامه‌ریزی‌شده یا نیاز privilege در سطح Plan را بازنویسی نمی‌کند؛
مرز privilege پیش از شروع rendering تعیین می‌شود. قواعد کامل rendering و
fallback در
[docs/TERMINAL_UI.md](docs/TERMINAL_UI.md) آمده است.

برای انتخاب دقیق Backend از `--from` استفاده کنید:

```bash
allp install git --from apt --dry-run
allp install pycharm --from snap --dry-run
allp install black --from pipx --dry-run
allp install typescript --from pnpm --dry-run
allp install ripgrep --from cargo --dry-run
allp install htop --from bazzite --dry-run
```

## Search و انتخاب تعاملی

دستور `allp install pycharm --dry-run` را اجرا کنید و **Apps and tools** را انتخاب کنید. تیک هر منبعی را که نمی‌خواهید بردارید. جست‌وجو فقط در منابع انتخاب‌شده انجام می‌شود.

![جست‌وجوی PyCharm در APT و Flatpak و Homebrew با تیک خالی Snap](docs/assets/terminal/sources.png)

برای جست‌وجوی مستقل، `allp search git --from apt --limit 6` را امتحان کنید. با **/** فیلتر را باز کنید، عبارت را بنویسید و **Enter** بزنید. دوباره **Enter** بزنید تا جزئیات مورد انتخابی را ببینید. **Esc** فیلتر را پاک می‌کند یا فهرست را می‌بندد.

![گزینهٔ دوم یعنی git-gui با توضیحاتش در پایین فهرست APT](docs/assets/terminal/search.png)

<details>
<summary>نمایش انتخاب محدوده و فهرست بسته‌های نصب‌شده</summary>

![سه محدودهٔ جست‌وجو پیش از انتخاب منابع](docs/assets/terminal/scope.png)

با `allp list --from apt --filter git --limit 6` بسته‌های نصب‌شده را بررسی کنید. برای چاپ مستقیم فهرست، گزینهٔ `--no-pager` را اضافه کنید.

![فهرست بسته‌های نصب‌شدهٔ APT با نمایش نسخهٔ git-man پایین فهرست](docs/assets/terminal/list.png)

</details>

اگر برای `search` یا `install` گزینه های `--from` و `--scope` داده نشود، Allp در Terminal تعاملی یکی از سه Scope را می پرسد:

- `apps`: Packageهای سیستم، Universal applicationها و Homebrew
- `dev`: اکوسیستم‌های Python، Node، Rust/Cargo، Go و PHP/Composer در `main`
- `all`: همه Sourceهای قابل استفاده

جست‌وجوی JSON، خروجی redirect شده و `--no-interactive` امکان پرسیدن این سؤال
را ندارند؛ بنابراین اگر `--from` یا `--scope` صریح نباشد، scope مؤثر `apps`
است. Backendهای واجد شرایط با حداکثر چهار worker هم‌زمان جست‌وجو می‌شوند.
اگر parser خروجی native را نشناسد، وضعیت `unrecognized_output` می‌دهد، نه
«بدون نتیجه». نتیجه‌های سالم در شکست جزئی حفظ می‌شوند و `complete=false` است.

خروجی کلاسیک برای هر نتیجه یک خط است و `-v` جزئیات identity، رابطه، artifact،
installer و metadata بومی را اضافه می‌کند. رابطه‌های canonical تأییدشده گروه
می‌شوند، رابطه‌های احتمالی در بخش هشدار روشن می‌آیند و نام‌های یکسانِ
تأییدنشده جدا می‌مانند. Allp می‌تواند رابطه را بشناسد، اما بین sourceهای
معنادار به‌جای کاربر تصمیم نمی‌گیرد.

نتیجه ها با سه برچسب نمایش داده می شوند: `Exact`، `Related` و `Fuzzy`. Matchهای Exact همیشه نمایش داده می شوند، Related برای هر Backend محدود است، و Fuzzy فقط با `--all` دیده می شود.

[راهنمای تصویری](docs/TERMINAL_GUIDE.fa.md) کلیدهای میان‌بر، مرور بسته‌های نصب‌شده، به‌روزرسانی، پروفایل‌ها و انتخاب درایورها را توضیح می‌دهد.

در حالت صفحه‌بندی کلاسیک، شماره‌ها ثابت می‌مانند. Space صفحه بعد، `b` صفحه قبل، `/` فیلتر، عدد انتخاب مستقیم، Enter انتخاب نتیجه Highlight شده یا اولین نتیجه قابل مشاهده، و `q` یا Escape لغو است.

## رفتار sudo و Root

روش پیشنهادی:

```bash
allp update
```

Allp معمولا باید با کاربر عادی اجرا شود. در اجرای نگهداری تاییدشده (`update`
یا `upgrade`)، اگر planی دسترسی Root بخواهد، Allp پس از تایید و پیش از داشبورد
یک‌بار `sudo -v` را اجرا می‌کند و سپس هر child ریشه‌ای را با `sudo -n --`
اجرا می‌کند. اگر credential بعداً منقضی شود، footer پاک می‌شود، `sudo -v`
خارج از داشبورد دوباره اجرا می‌شود و فقط پس از موفقیت داشبورد ادامه می‌یابد؛
شکست آن به‌صورت عملیات مسدودشده گزارش می‌شود. Allp گذرواژه را نمی‌خواند یا
ذخیره نمی‌کند. در جریان‌های دیگر، فقط childی که plan به Root نیاز دارد elevated
می‌شود. Dry run هیچ وقت sudo را اجرا نمی‌کند.

اگر عمدا اجرا کنید:

```bash
sudo allp update
```

Allp دوباره sudo اضافه نمی کند. عملیات Root مستقیم اجرا می شوند و عملیات user-scoped مثل Homebrew، Python، Node، Rust/Cargo، Go، PHP/Composer و Flatpak-user در صورت وجود `SUDO_USER` با کاربر اصلی اجرا می شوند.

گزینه `--yes` فقط تایید نهایی خود Allp را رد می‌کند و به‌طور عمومی فلگ تایید
به ابزار Native اضافه نمی‌کند: APT upgrade فلگ مستند `-y` را می‌گیرد، اما APT
metadata refresh همچنان `apt-get update` و بدون `-y` است.

## Snap، discovery و exact resolution

وقتی `/run/snapd.socket` قابل دسترس باشد، Snap ابتدا از REST API محلی snapd استفاده می کند. discovery گسترده و exact resolution دو درخواست جدا هستند:

```text
GET /v2/find?q=<encoded-query>&scope=wide
GET /v2/find?name=<encoded-canonical-name>
```

نتیجه discovery هیچ وقت مستقیم Plan نصب نیست. بعد از انتخاب، exact resolution این داده ها را بررسی می کند:

- نام canonical package و عنوان نمایشی؛
- publisher و وضعیت verification؛
- confinement؛
- معماری های قابل استفاده؛
- track و channel؛
- وجود stable channel؛
- وضعیت نصب.

پاسخ معتبر `404` با `kind: snap-not-found` یعنی package unavailable است. این transport failure نیست و باعث اجرای fallback یعنی `snap info` نمی شود. Allp قبل از sudo یا install متوقف می شود. گزینه `Try another installer` نتیجه های قبلی را دور می ریزد، Snap را exclude می کند و Backendهای دیگر را واقعا دوباره اجرا می کند.

CLI fallback فقط وقتی مجاز است که socket وجود نداشته باشد یا permission/connect مشکل داشته باشد، endpoint پشتیبانی نشود، یا پاسخ snapd قابل شناسایی نباشد. دلیل دقیق fallback در diagnostics باقی می ماند. معیار موفقیت CLI همان exit status است؛ warning روی stderr با exit code صفر failure محسوب نمی شود.

نصب REST با `POST /v2/snaps/<name>` انجام می شود و برای classic فقط همان موقع `"classic": true` می فرستد. سپس `/v2/changes/<id>` تا وضعیت نهایی poll می شود. در fallback CLI، metadata کلاسیک فلگ `--classic` را اضافه می کند:

```bash
allp install pycharm --from snap --dry-run
# در حالت CLI fallback:
snap install pycharm --classic
```

برای Snapهای strict، فلگ یا فیلد classic اضافه نمی شود. اگر stable channel وجود نداشته باشد، یا چند stable track بدون default امن وجود داشته باشد، Allp silent choice انجام نمی دهد.

## Flatpak و prerequisiteها

Flatpak چهار حالت جدا دارد: نصب نیست، نصب است ولی remote ندارد، remote دارد، یا Backend error. remoteها با این خروجی machine-readable خوانده می شوند:

```bash
flatpak remotes --columns=name,title,url,filter,options
```

نبود remote یعنی catalog قابل جستجو وجود ندارد، نه این که package match نشده است. Allp می تواند Plan جداگانه user-scoped برای Flathub نشان دهد، اما هیچ وقت آن را خودکار اضافه نمی کند. `--yes` به تنهایی اجازه bootstrap executable، service یا remote را نمی دهد؛ حالت unattended به هر دو `--yes --allow-bootstrap` نیاز دارد و Plan دقیق قبل از اجرا چاپ می شود.

Providerهای ساختاریافته APT، DNF، Pacman، Zypper و APK می توانند در mappingهای شناخته شده نصب Flatpak یا Snap را Plan کنند. بعد از تایید و اجرا، capability و Backend دوباره detect می شوند و فقط پس از verification عملیات اصلی ادامه پیدا می کند. نتیجه Flatpak، application ID، branch، remote، version، name و description را نگه می دارد و نصب با remote و application ID انجام می شود.

## Python و Node

در Python، Source برابر PyPI است و pip، pipx و uv نقش Installer دارند. در Node، Source برابر npm registry است و npm، pnpm و Yarn نقش Installer دارند. در Rust، Source برابر crates.io و Installer برابر Cargo است. صرفا مشابه بودن نام، یک package رجیستری را official نمی کند و Fuzzy matchهای Python/Node/Rust به صورت خودکار نصب نمی شوند.

```bash
allp search openai --from python
allp install black --from pipx --dry-run
allp search typescript --from node
allp install typescript --from pnpm --dry-run
allp update --scope dev --target all --dry-run
```

## Dry Run و JSON

Dry run همچنان discovery، search، انتخاب، validation metadata و ساخت execution plan را انجام می دهد. فقط اجرای دستور Native تغییردهنده را رد می کند.

```bash
allp install git --dry-run
allp install pycharm --from snap --dry-run
allp update --dry-run
```

نمونه JSON:

```bash
allp detect --json
allp search git --json
allp list --json
allp info git --json
allp update --dry-run --json
```

خروجی انسانی با JSON stdout مخلوط نمی شود.

## Update، Self-Update و Doctor

`allp update` در حالت پیش فرض ابتدا repository قابل اعتماد `allp-manager/allp-manager` را برای نسخه جدید بررسی می کند و بعد سراغ Backendها می رود. phaseها شامل self-update، refresh platform/capability، planning، confirmation، execution و summary هستند.

```bash
allp doctor
allp self-update --check-only
allp self-update --offline
allp update --check-only
allp update --skip-self-update
allp update --self-only
allp update --offline
allp update --update-channel prerelease
```

نصب تازه از channel پایدار و tag‌شده استفاده می‌کند. نصب آلفای مهاجرت‌کرده ممکن است channel verified و continuous شاخه `main` را حفظ کند؛ انتخاب stable، continuous و prerelease صریح و persist می‌شود. Release پایدار باید `allp-release-manifest.json` معتبر داشته باشد و build continuous از manifest اختصاصی و workflow identity مورد اعتماد استفاده می‌کند. ابتدا SemVer پایه و سپس build revision مقایسه می‌شود؛ asset بر اساس OS، معماری، libc، فرمت executable و target انتخاب می‌شود و target ناسازگار بدون staging گزارش می‌شود.

اگر build نصب‌شده از channel انتخاب‌شده جدیدتر باشد، Allp وضعیت جداگانهٔ
`LocalAhead` را گزارش می‌کند و downgrade انجام نمی‌دهد؛ این وضعیت «up to date»
نامیده نمی‌شود.

باینری‌ای که با `make reinstall` نصب می‌شود provenance محلی/development دارد. وقتی continuous صریحاً انتخاب شده باشد، build جدید و verifiedِ `main` را دنبال می‌کند؛ حتی اگر revision محلیِ `1` با revision CI یکسان باشد. تأیید معمول برای جایگزینی همچنان باقی می‌ماند.

Download فقط HTTPS، با timeout، redirect و size limit و فقط برای repository، tag و asset دقیق انجام می شود. SHA-256، مسیرهای archive و نسخه binary staged قبل از نصب بررسی می شوند. در Linux/macOS جایگزینی با staging هم فایل سیستم، backup rollback و verification نهایی انجام می شود؛ برای مسیر non-writable فقط helper کوچک elevate می شود. Windows از helper deferred استفاده می کند. re-execution محافظت شده باعث می شود `allp update` فقط یک بار ادامه یابد و loop نسازد. حالت offline با GitHub یا remote sourceها تماس نمی گیرد.

`allp doctor` اطلاعات platform، user، path و ownership/writability باینری، executableهای resolved، Backendها، socket مربوط به Snap، remoteهای Flatpak، update source، release target و مسیرهای cache/state/config را بدون token یا environment خصوصی گزارش می کند.

## Makefile

Makefile ریشه پروژه workflowهای توسعه، نصب و release محلی را با دستورهای شفاف
اجرا می کند:

```bash
make help
make fmt
make fmt-check
make check
make clippy
make test
make architecture
make build
make release
make quality
make run ARGS="search git"
make doctor
make version
make git-status
make docs-check
make install
make reinstall
make uninstall
make install-user
make install-check
```

هدف های `make install`، `make reinstall` و `make uninstall` فقط برای مدیریت
`/usr/local/bin/allp` از sudo استفاده می کنند. این هدف ها Package بومی نصب
نمی کنند، عملیات package-manager را اجرا نمی کنند، commit/push/tag/publish
انجام نمی دهند، و failureها را مخفی نمی کنند.

`make reinstall` اکنون اگر shell شما `allp` را از مسیر دیگری (مثلا
`~/.local/bin/allp`) resolve کند، هشدار می‌دهد. بعد از نصب `make install-check`
را اجرا کنید؛ اگر هدف شما نسخهٔ user-local است، آن را آگاهانه با
`make install-user` rebuild کنید.

## workflow انتشار محلی

workflow انتشار صریح است. مرحله آماده سازی محلی چیزی push نمی کند، GitHub
Release نمی سازد و assetی upload نمی کند. GitHub Release فقط وقتی ساخته می شود
که tag نسخه ای مثل `v0.5.0` push شود.

یک بار در هر clone:

```bash
make hooks-install
```

آماده سازی نسخه بعدی به صورت صریح:

```bash
make release-prepare BUMP=patch
# یا:
make release-prepare VERSION=0.5.0
```

`release-prepare` نسخه package، فایل Cargo.lock از مسیر Cargo، CHANGELOG،
اشاره های نسخه در READMEها، title قابل track مثل
`release/RELEASE_TITLE_v0.5.0.txt`، و draft قابل track مثل
`release/RELEASE_NOTES_v0.5.0.md` را به روز می کند و بعد `make quality` را
اجرا می کند. فقط اگر quality gate موفق باشد marker محلی و ignored نوشته می شود.

فایل های آماده شده را مثل همیشه commit کنید، مثلا از VS Code Source Control:

```text
release: Allp v0.5.0
```

فقط commitی که subject آن با `release:` شروع شود و با marker آماده شده همخوان
باشد finalize می شود. hook بعد از commit این خروجی های محلی را می سازد:

- tag محلی annotated با نام `v0.5.0`
- `dist/allp-v0.5.0-source.tar.gz`
- `dist/allp-v0.5.0-source.tar.gz.sha256`
- `dist/RELEASE_NOTES_v0.5.0.md`

آرشیو سورس از همان tag commit شده با `git archive` ساخته می شود. commitهای
معمولی مثل `fix: improve Snap parsing` نسخه را تغییر نمی دهند، tag نمی سازند،
و خروجی `dist/` تولید نمی کنند. برای بررسی وضعیت از `make release-status` و
برای تست automation در repositoryهای موقت از `make release-workflow-test`
استفاده کنید. نمونه taskهای VS Code در `contrib/vscode/tasks.json` قرار دارد،
چون `.vscode/` حالت editor-local دارد و ignored است.

وقتی tag محلی release آماده شد، `make release-push` را به صورت صریح اجرا کنید.
این target commit انتشار، annotated tag، و اشاره tag به همان commit را بررسی
می‌کند و بعد شاخهٔ فعلی و تگ همخوان را می‌فرستد. شاخهٔ `release-candidate-*`
برای ساخت فایل‌های کاندید است. گردش‌کار تگ پس از تأیید تست‌های همان کامیت Stable،
باینری‌های Linux، macOS، Windows و Android را همراه آرشیو سورس، checksumها و
manifest به‌روزرسانی منتشر می‌کند.

## عیب یابی

| مشکل | راهنمایی |
|---|---|
| قفل APT | صبر کنید Package Manager فعلی تمام شود. Lock fileهای dpkg را حذف نکنید. |
| مشکل DNF/RPM database | Permission یا سلامت rpmdb را بررسی و اصلاح کنید. |
| تغییر package روی host Bazzite | ابتدا Homebrew، Flatpak یا container را ترجیح دهید؛ اگر layering ضروری است، Plan مربوط به rpm-ostree را بررسی و پس از پایان reboot کنید. |
| نبودن pip، pipx یا uv | `allp detect --verbose` را اجرا کنید و ابزار مورد نیاز را آگاهانه نصب یا تنظیم کنید. |
| Permission برای npm global | prefix مربوط به npm را user-owned کنید یا از Node manager کاربری استفاده کنید؛ Allp برای npm global sudo اضافه نمی کند. |
| Cargo upgrade در دسترس نیست | crate اختیاری `cargo-update` را آگاهانه نصب کنید، یا binaryهای Cargo را دستی نگهداری کنید. |
| Flatpak بدون remote | `allp doctor` را اجرا کنید و فقط در صورت نیاز Plan جداگانه Flathub را تایید کنید. |
| Snap exact unavailable | diagnostics و `allp doctor` را ببینید؛ REST `snap-not-found` معتبر authoritative است. |
| Snap CLI fallback | diagnostics دلیل fallback و argv/stdout/stderr دقیق را نشان می دهد. |
| Self-update unavailable | `allp self-update --check-only -v`؛ target ناسازگار باینری فعلی را تغییر نمی دهد. |

## مدل امنیتی

Allp دستورها را به صورت executable path و argument vector نگه می دارد و Package Managerها را از طریق `sh -c` اجرا نمی کند. خروجی ابزارهای Native داده است، نه کد. Bootstrapها Planهای جدا هستند. Self-update repository خارجی، asset name ناامن، manifest خراب، checksum اشتباه، archive traversal و staged version اشتباه را رد می کند. state شامل credential نیست. Allp sudo password ذخیره نمی کند و telemetry ندارد؛ هر confirmation flag مخصوص یک عملیات در Plan بررسی‌شدهٔ آن صریح است.

برای گزارش مشکل امنیتی [SECURITY.md](SECURITY.md) را ببینید.

## معماری

```text
CLI -> platform/capabilities -> requirements -> discovery -> operation -> backend -> execution
                                      |             |             |
                                  bootstrap     alternatives   diagnostics
CLI -> self_update -> release manifest -> verified replacement -> guarded re-execution
```

Backendها syntax، transport REST/CLI و parser خود را نگه می دارند. Operationهای عمومی capability، alternative، انتخاب، confirmation و Plan immutable را هماهنگ می کنند. Providerهای bootstrap از Backend نیازمند جدا هستند. Runner اجرای مستقیم process، streaming خروجی، sudo و de-escalation را مدیریت می کند.

برای جزئیات بیشتر: [ARCHITECTURE.md](ARCHITECTURE.md)، [docs/BACKEND_CONTRACT.md](docs/BACKEND_CONTRACT.md)، [docs/PRIVILEGE_MODEL.md](docs/PRIVILEGE_MODEL.md).

## توسعه

```bash
cargo fmt --all
cargo fmt --all -- --check
cargo check --all-targets
cargo clippy --all-targets --all-features -- -D warnings
cargo test --all-targets
bash scripts/check-architecture.sh
cargo build --release
make quality
```

برای رفتار Package Managerها از fake executable و fixture استفاده کنید. تست ها نباید عملیات destructive واقعی روی Package Managerها انجام دهند.

## مشارکت

Parser و flagهای مخصوص هر Backend باید داخل همان Backend بمانند. برای تغییر parser fixture اضافه کنید. قرارداد CLI، JSON، privilege، dry-run و UI ترمینال را حفظ کنید. [CONTRIBUTING.md](CONTRIBUTING.md) را ببینید.

## Roadmap

کارهای نزدیک شامل validation روی distroهای واقعی، fixtureهای بیشتر، انتخاب‌گر
تعاملی channel در Snap، تست عمیق‌تر signal/trusted-path و اعتبارسنجی Homebrew
روی host واقعی Homebrew، Cargo و Bazzite است. نسخهٔ ۰.۵.۰ مدیریت ابزارهای binary
Rust/Cargo و پشتیبانی transactional از rpm-ostree در Bazzite را اضافه می‌کند؛
TUI تمام‌صفحه و GUI گسترده‌تر، همراه با اکوسیستم‌هایی مثل RubyGems و Maven/Gradle، همچنان کارهای بعدی هستند.

[ROADMAP.md](ROADMAP.md) و [TODO.md](TODO.md) را ببینید.

## Changelog

نسخهٔ Stable `0.6.13` امکان انتخاب در همان ترمینال را برای جست‌وجو، نصب، به‌روزرسانی، پروفایل‌ها و درایورهای اوبونتو اضافه می‌کند. نوار پیشرفت حین اجرا در پایین ترمینال می‌ماند. جزئیات در [CHANGELOG.md](CHANGELOG.md) است.

## محدودیت های شناخته شده

- Allp هنوز Public Alpha است و audit امنیتی کامل نشده است.
- انتخاب چند track/channel در Snap محافظه کارانه است و ممکن است به دستور Native `snap` نیاز داشته باشد.
- Release قدیمی GitHub بدون manifest و binary سازگار نمی تواند خودکار self-update شود.
- Backendهای Experimental باید روی سیستم های واقعی بیشتری اعتبارسنجی شوند.
- سیاست های پروژه ای Python و Node عمدا محتاطانه هستند؛ نگهداری Cargo هم dependencyهای پروژه را عمداً پوشش نمی‌دهد.
- پشتیبانی rpm-ostree و Cargo هنوز به validation روی hostهای واقعی بیشتری نیاز دارد.
- signal forwarding و trusted-path validation عمیق تر هنوز کار آینده است.

## مجوز

MIT. فایل [LICENSE](LICENSE) را ببینید.


## جامعه و حمایت

- [تلگرام](https://t.me/im_wrench)
- [حمایت از نگه‌دارنده پروژه](https://daramet.com/wrench)
