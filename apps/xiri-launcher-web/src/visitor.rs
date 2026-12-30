//! What the browser says about the visitor, as pure functions of the strings it hands over.
//!
//! Kept apart from `web.rs` (which only compiles for wasm32) so the parsing is tested on every
//! target: `main.rs` includes this module for wasm32 and for tests.

use xiri_launcher_core::{Arch, Os, Platform};

/// The `?lang=xx` tags in `href`, in order, as `XIRI_LAUNCHER_LOCALE` does on the desktop.
/// A `?` inside the fragment is not a query, and the fragment is not part of a tag. Keys and
/// values are percent-decoded, as a shared link may carry `?lang=pt%2DBR`.
pub(crate) fn lang_tags_from_href(href: &str) -> Vec<String> {
    let href = href.split('#').next().unwrap_or(href);
    let Some((_, query)) = href.split_once('?') else { return Vec::new() };
    query
        .split('&')
        .filter_map(|pair| pair.split_once('='))
        .filter(|(key, _)| percent_decode(key) == "lang")
        .map(|(_, value)| percent_decode(value))
        .filter(|value| !value.is_empty())
        .collect()
}

/// `%XX` escapes as the bytes they name; a `%` not followed by two hex digits stays literal.
/// `+` stays literal too: this is a URL query, not a form submission.
fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let hex = |b: u8| (b as char).to_digit(16).map(|d| d as u8);
        if bytes[i] == b'%'
            && let (Some(hi), Some(lo)) = (bytes.get(i + 1).copied().and_then(hex), bytes.get(i + 2).copied().and_then(hex))
        {
            out.push(hi * 16 + lo);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// User-agent tokens for visitors that name a desktop system they cannot run a desktop
/// download for: phones, tablets, TVs, consoles, e-readers, cars, headsets and the long
/// tail of embedded browsers and equipment agents below. Matching is by substring on the
/// lowercased agent, so a token that contains another token is redundant, and a duplicate
/// does nothing: the test at the bottom keeps the list free of both.
const NO_PLATFORM_TOKENS: &[&str] = &[
    "iphone",
    "ipad",
    "ipod",
    "android",
    "windows phone",
    "windows ce",
    "windows mobile",
    // Windows 95/98/ME name "Windows" too, but no current download runs on them;
    // spelled out they used to read as the Windows x64 default. The short Win9x
    // spellings never named a platform, and stay that way here.
    "windows 95",
    "windows 98",
    "windows me",
    "win95",
    "win98",
    "win9x",
    "winme",
    // The Windows releases before those name "Windows" too: NT 3.x/4.0 and
    // 3.1 (Win16) run no current download either, and spelled out they
    // used to read as the Windows x64 default.
    "windows nt 3",
    "windows nt 4",
    "windows 3.1",
    "win16",
    // Windows NT 5.x (2000, XP and Server 2003) names "Windows" too, but
    // the current Rust-built download needs a newer Windows, so spelled
    // out it used to read as the Windows x64 default. The spelled-out
    // 2000/XP names never named the NT version, and stay covered here.
    "windows nt 5",
    "windows 2000",
    "windows xp",
    "winxp",
    // Windows NT 6.x (Vista, 7, 8 and 8.1) names "Windows" too, but the
    // current Rust-built download needs Windows 10 or newer, so spelled
    // out or by NT version it used to read as the Windows x64 default.
    // "windows 8" also covers the spelled-out 8.1.
    "windows nt 6",
    "windows vista",
    "windows 7",
    "windows 8",
    // The same pre-10 NT releases spelled the short way the desktop check
    // below also accepts ("WinNT 6.1" without the word Windows) run no
    // current download just the same; without these they used to read
    // as the Windows x64 default. "winnt 10" stays unlisted: NT 10 is
    // Windows 10/11, which the download supports.
    "winnt 6",
    "winnt 5",
    "winnt 4",
    "winnt 3",
    // The pre-10 server releases spelled out by year name "Windows" too:
    // Server 2003 is NT 5.2, 2008/2008 R2 are NT 6.0/6.1 and 2012/2012 R2
    // are NT 6.2/6.3, all below the Windows 10 minimum, so spelled out
    // they used to read as the Windows x64 default. Server 2016 and newer
    // are NT 10-based and stay unlisted: the download supports them.
    "windows server 2012",
    "windows server 2008",
    "windows server 2003",
    // The pre-10 server editions whose names put a word between "Windows"
    // and "Server" miss the year tokens above, yet name "Windows" just the
    // same: Home Server (NT 5.2/6.1), Small Business Server (NT 5.2 to
    // 6.1) and MultiPoint Server (NT 6.1/6.2) never had an NT 10 release,
    // so their names alone turn them away; Essential Business Server 2008
    // (NT 6.0) is already turned away by the "essential" token below.
    // Storage Server did reach NT 10 (2016 and newer), so only
    // its pre-10 years are listed and the newer ones keep the download.
    "windows home server",
    "windows small business server",
    "windows multipoint server",
    "windows storage server 2012",
    "windows storage server 2008",
    "windows storage server 2003",
    // The remaining pre-10 server editions with words between "Windows"
    // and "Server" miss the year tokens the same way: HPC Server (NT
    // 6.0/6.1), Web Server (NT 6.0/6.1), Compute Cluster Server (NT
    // 5.2) and Unified Data Storage Server (NT 5.2) never had an NT 10
    // release either, so their names alone turn them away.
    "windows hpc server",
    "windows web server",
    "windows compute cluster server",
    "windows unified data storage server",
    // The pre-10 client/embedded editions spelled out by name miss the
    // NT-version and year tokens above, yet name "Windows" just the
    // same: Fundamentals for Legacy PCs (NT 5.1), Thin PC (NT 6.1) and
    // the Embedded POSReady/Standard/Enterprise lines (NT 5.1 to 6.2)
    // never had an NT 10 release under these names, so their names
    // alone turn them away. The NT 10-based IoT editions spell
    // "Windows 10 IoT" and stay unlisted.
    "windows fundamentals",
    "windows thin pc",
    "windows embedded posready",
    "windows embedded standard",
    "windows embedded enterprise",
    // The other Embedded lines name "Windows" the same way and run no
    // desktop download either: Compact (the CE successor), Handheld
    // (enterprise PDAs), Automotive (cars) and NavReady (GPS units)
    // are CE-based, and Embedded 8/8.1 (NT 6.2/6.3, the Industry
    // line included) is below the Windows 10 minimum. Embedded 8
    // Standard is already turned away by the Standard token above.
    "windows embedded compact",
    "windows embedded handheld",
    "windows embedded automotive",
    "windows embedded navready",
    "windows embedded 8",
    // The remaining Embedded names miss the tokens above the same way:
    // Embedded CE (the CE line under its later name, which contains no
    // "windows ce"), NT Embedded 4.0 (which contains no "windows nt 4"),
    // Embedded for Point of Service (the XP-based point-of-sale line)
    // and Embedded Industry spelled without the 8.1 all name "Windows"
    // and run no desktop download. XP Embedded needs no token of its
    // own: it already contains "windows xp" above.
    "windows embedded ce",
    "windows nt embedded",
    "windows embedded for point of service",
    "windows embedded industry",
    // The classic Windows releases spelled by edition name miss the
    // version tokens above, yet name "Windows" just the same:
    // Millennium Edition is ME, for Workgroups is 3.11, and the NT
    // Workstation/Server/Terminal Server names are NT 3.x/4.0 only
    // (later servers spell the year, not "NT Server"). The 3.0/2.0/1.0
    // releases predate 3.1 the same way; "windows 1.0" cannot match
    // "Windows 10.0", which has no dot after the 1. Windows 3.11
    // needs no token of its own: it already contains "windows 3.1".
    "windows millennium",
    "windows for workgroups",
    "windows nt workstation",
    "windows nt server",
    "windows nt terminal",
    "windows 3.0",
    "windows 2.0",
    "windows 1.0",
    // Windows RT tablets and Windows 10 Mobile phones name "Windows" too,
    // but neither runs a desktop download: RT only ran Store apps, and
    // the mobile release is a phone system. Spelled out they used to
    // read as the Windows x64 default; the short Win10 Mobile spelling
    // never named a platform, and stays that way here.
    "windows rt",
    "windows 10 mobile",
    "win10 mobile",
    // NT 10-based editions that still run no desktop download name
    // "Windows" the same way: IoT Core has no desktop shell, Team is
    // the Surface Hub system, Holographic is the headset system (the
    // HoloLens token below only covers agents that name the device),
    // and S mode only runs Store apps until switched out of. IoT
    // Enterprise is a full desktop system and stays unlisted, as do
    // the ordinary Windows 10/11 editions. The S tokens carry their
    // delimiters so a following word starting with "s" stays out.
    "windows 10 iot core",
    "windows iot core",
    "windows 10 team",
    "windows holographic",
    "windows 10 s;",
    "windows 10 s)",
    "windows 10 s ",
    "windows 11 s;",
    "windows 11 s)",
    "windows 11 s ",
    // The S editions are also spelled with the base edition between the
    // release and the S ("Windows 10 Home S", "Windows 11 Pro S"),
    // which the bare-S tokens above miss; they run Store apps only
    // just the same. The delimiters keep a following word starting
    // with "s" out, as above, and the space form also covers the
    // "Home S mode" spelling.
    "windows 10 home s;",
    "windows 10 home s)",
    "windows 10 home s ",
    "windows 11 home s;",
    "windows 11 home s)",
    "windows 11 home s ",
    "windows 10 pro s;",
    "windows 10 pro s)",
    "windows 10 pro s ",
    "windows 11 pro s;",
    "windows 11 pro s)",
    "windows 11 pro s ",
    // The other NT 10-based editions that name "Windows" but take no
    // desktop download: Windows 11 SE (the education edition) only runs
    // approved apps and cannot install arbitrary desktop programs, and
    // Server Core and Nano Server have no desktop shell at all. The SE
    // tokens carry their delimiters, like the S tokens above, so a
    // following word starting with "se" stays out; ordinary Windows
    // Server releases keep their download, as the desktop table shows.
    "windows 11 se;",
    "windows 11 se)",
    "windows 11 se ",
    "windows server core",
    "nano server",
    // The S mode editions are also spelled the official way, with the
    // "in" between the release and the mode ("Windows 11 Home in S
    // mode"), which the bare-S tokens above miss; and
    // Windows 10X, the cancelled dual-screen system, would only have
    // run Store and containerized apps, never an arbitrary desktop
    // download. Both name "Windows" and used to read as the x64
    // default. The plain "in s mode" phrase only ever describes
    // Windows, so one token covers every release spelling.
    "in s mode",
    "windows 10x",
    // The install/recovery environments and the modular core name
    // "Windows" too, but none of them is a desktop that takes the
    // download: Windows PE (the preinstallation environment, spelled
    // out) and the Windows Recovery Environment only run setup and
    // repair tools, and Windows Core OS is the shell-less modular
    // base under editions like 10X and Holographic. The PE tokens
    // carry their delimiters, like the S tokens above, so a word
    // starting with "pe" after "Windows" stays out; the short
    // WinPE/WinRE spellings never named a platform and stay that way.
    "windows pe;",
    "windows pe)",
    "windows pe ",
    "windows preinstallation",
    "windows recovery environment",
    "windows core os",
    // The headset and meeting-room systems are also spelled without
    // the release the tokens above expect: Windows Mixed Reality is
    // the Holographic headset system under its product name, Windows
    // Team is the Surface Hub system without the 10, and an agent
    // naming the Surface Hub itself names that same meeting-room
    // board. None of them takes the desktop download. The Team
    // tokens carry their delimiters, like the S tokens above, so a
    // following Teams app name stays out.
    "windows mixed reality",
    "windows team;",
    "windows team)",
    "windows team ",
    "surface hub",
    // Classic Mac OS (1 to 9) names "Mac OS" too, but it predates Mac OS X
    // and runs no current download; spelled out without a PowerPC CPU it used
    // to read as the Mac x64 default. The 68K machines of that era are turned
    // away by the CPU list below. The release 1 tokens carry the delimiter
    // that follows them, because a bare "mac os 1" is also a prefix of the
    // two-digit releases that must keep their download.
    "mac os 9",
    "mac os 8",
    "mac os 7",
    "mac os 6",
    "mac os 5",
    "mac os 4",
    "mac os 3",
    "mac os 2",
    "mac os 1.",
    "mac os 1;",
    "mac os 1)",
    "mac os 1 ",
    // The same classic releases spelled without the space ("MacOS 9")
    // name the shorter form the desktop check below also accepts, and
    // without these they used to read as the Mac x64 default. The
    // release 1 tokens carry their delimiters for the same reason.
    "macos 9",
    "macos 8",
    "macos 7",
    "macos 6",
    "macos 5",
    "macos 4",
    "macos 3",
    "macos 2",
    "macos 1.",
    "macos 1;",
    "macos 1)",
    "macos 1 ",
    // Mac OS X 10.4/10.5 (Tiger/Leopard) names "Mac OS" too, but it predates
    // every current download; spelled out with an Intel CPU or none at all
    // it used to read as the Mac x64 default. Both the underscored and the
    // dotted spellings agents use are covered.
    // The same 10.4/10.5 spelled the shorter ways the desktop check
    // below also accepts ("MacOS", "OSX", "OS X" without the word Mac)
    // predate every current download just the same; without these
    // they used to read as the Mac x64 default. The "os x" tokens
    // also cover the "Mac OS X" spelling, which contains them.
    "macos 10_5",
    "macos 10_4",
    "macos 10.5",
    "macos 10.4",
    "osx 10_5",
    "osx 10_4",
    "osx 10.5",
    "osx 10.4",
    "os x 10_5",
    "os x 10_4",
    "os x 10.5",
    "os x 10.4",
    // Mac OS X 10.2/10.3 (Jaguar/Panther) is older still and names "Mac OS"
    // too; spelled out with no PowerPC CPU named it used to read as the
    // Mac x64 default. Both spellings agents use are covered, as above.
    // The same 10.2/10.3 spelled the shorter ways the desktop check
    // below also accepts ("MacOS", "OSX", "OS X" without the word Mac)
    // predate every current download just the same; without these
    // they used to read as the Mac x64 default. The "os x" tokens
    // also cover the "Mac OS X" spelling, which contains them.
    "macos 10_3",
    "macos 10_2",
    "macos 10.3",
    "macos 10.2",
    "osx 10_3",
    "osx 10_2",
    "osx 10.3",
    "osx 10.2",
    "os x 10_3",
    "os x 10_2",
    "os x 10.3",
    "os x 10.2",
    // Mac OS X 10.0/10.1 (Cheetah/Puma) is the oldest of all and names
    // "Mac OS" too; spelled out with no PowerPC CPU named it used to read
    // as the Mac x64 default. The 10.1 tokens carry the delimiter that
    // follows them, because a bare "10_1"/"10.1" is also a prefix of the
    // 10.10-10.15 agents that must keep their download.
    // The same 10.0/10.1 spelled the shorter ways the desktop check
    // below also accepts ("MacOS", "OSX", "OS X" without the word Mac)
    // predate every current download just the same; without these
    // they used to read as the Mac x64 default. The "os x" tokens
    // also cover the "Mac OS X" spelling, which contains them.
    "macos 10_1_",
    "macos 10_1;",
    "macos 10_1)",
    "macos 10_1 ",
    "macos 10.1.",
    "macos 10.1;",
    "macos 10.1)",
    "macos 10.1 ",
    "macos 10_0",
    "macos 10.0",
    "osx 10_1_",
    "osx 10_1;",
    "osx 10_1)",
    "osx 10_1 ",
    "osx 10.1.",
    "osx 10.1;",
    "osx 10.1)",
    "osx 10.1 ",
    "osx 10_0",
    "osx 10.0",
    "os x 10_1_",
    "os x 10_1;",
    "os x 10_1)",
    "os x 10_1 ",
    "os x 10.1.",
    "os x 10.1;",
    "os x 10.1)",
    "os x 10.1 ",
    "os x 10_0",
    "os x 10.0",
    // Mac OS X 10.6/10.7 (Snow Leopard/Lion) names "Mac OS" too, but it
    // likewise predates every current download; spelled out with an
    // Intel CPU or none at all it used to read as the Mac x64 default.
    // Both spellings agents use are covered, as above.
    // The same 10.6/10.7 spelled the shorter ways the desktop check
    // below also accepts ("MacOS", "OSX", "OS X" without the word Mac)
    // predate every current download just the same; without these
    // they used to read as the Mac x64 default. The "os x" tokens
    // also cover the "Mac OS X" spelling, which contains them.
    "macos 10_7",
    "macos 10_6",
    "macos 10.7",
    "macos 10.6",
    "osx 10_7",
    "osx 10_6",
    "osx 10.7",
    "osx 10.6",
    "os x 10_7",
    "os x 10_6",
    "os x 10.7",
    "os x 10.6",
    // Mac OS X 10.8/10.9 (Mountain Lion/Mavericks) names "Mac OS" too,
    // but it likewise predates every current download; spelled out with
    // an Intel CPU or none at all it used to read as the Mac x64 default.
    // Both spellings agents use are covered, as above.
    // The same 10.8/10.9 spelled the shorter ways the desktop check
    // below also accepts ("MacOS", "OSX", "OS X" without the word Mac)
    // predate every current download just the same; without these
    // they used to read as the Mac x64 default. The "os x" tokens
    // also cover the "Mac OS X" spelling, which contains them.
    "macos 10_9",
    "macos 10_8",
    "macos 10.9",
    "macos 10.8",
    "osx 10_9",
    "osx 10_8",
    "osx 10.9",
    "osx 10.8",
    "os x 10_9",
    "os x 10_8",
    "os x 10.9",
    "os x 10.8",
    // Mac OS X 10.10/10.11 (Yosemite/El Capitan) names "Mac OS" too,
    // but the macOS download needs 11.0 or newer, so spelled out with
    // an Intel CPU or none at all it used to read as the Mac x64
    // default. Both spellings agents use are covered, as above; the
    // 10.1 tokens above keep their delimiters, so these two-digit
    // versions are not caught by them and need their own.
    // The same 10.10/10.11 spelled the shorter ways the desktop check
    // below also accepts ("MacOS", "OSX", "OS X" without the word Mac)
    // predate the macOS 11.0 minimum just the same; without these
    // they used to read as the Mac x64 default. The "os x" tokens
    // also cover the "Mac OS X" spelling, which contains them.
    "macos 10_11",
    "macos 10_10",
    "macos 10.11",
    "macos 10.10",
    "osx 10_11",
    "osx 10_10",
    "osx 10.11",
    "osx 10.10",
    "os x 10_11",
    "os x 10_10",
    "os x 10.11",
    "os x 10.10",
    // Mac OS X 10.12/10.13 (Sierra/High Sierra) names "Mac OS" too,
    // but the macOS download needs 11.0 or newer, so spelled out with
    // an Intel CPU or none at all it used to read as the Mac x64
    // default. Both spellings agents use are covered, as above.
    // The same versions spelled the shorter ways the desktop check
    // below also accepts ("MacOS", "OSX", "OS X" without the word Mac)
    // predate the macOS 11.0 minimum just the same; without these
    // they used to read as the Mac x64 default. The "os x" tokens
    // also cover the "Mac OS X" spelling, which contains them.
    "macos 10_13",
    "macos 10_12",
    "macos 10.13",
    "macos 10.12",
    "osx 10_13",
    "osx 10_12",
    "osx 10.13",
    "osx 10.12",
    "os x 10_13",
    "os x 10_12",
    "os x 10.13",
    "os x 10.12",
    // macOS 10.14 (Mojave) likewise predates the macOS 11.0 minimum, so
    // spelled out with an Intel CPU or none at all it used to read as the
    // Mac x64 default. Both spellings agents use are covered, as above.
    // 10.15 is deliberately not listed: modern browsers freeze the agent
    // at 10_15_7 on macOS 11 and newer, so blocking it would turn away
    // supported Macs.
    // The same 10.14 spelled the shorter ways the desktop check below also
    // accepts ("MacOS", "OSX", "OS X" without the word Mac) predates the
    // macOS 11.0 minimum just the same; without these it used to read as
    // the Mac x64 default. The "os x" tokens also cover the "Mac OS X"
    // spelling above, which contains them. 10.15 stays unlisted for the
    // frozen-agent reason above, in every spelling.
    "macos 10_14",
    "macos 10.14",
    "osx 10_14",
    "osx 10.14",
    "os x 10_14",
    "os x 10.14",
    // Other phone, tablet and TV systems that name a desktop OS they cannot run downloads
    // for: Tizen and webOS claim Linux, BlackBerry, KaiOS and Symbian claim Linux or Windows,
    // and Opera Mini/Mobi and IEMobile are phone browsers whatever system they name.
    "blackberry",
    "bb10",
    "playbook",
    "tizen",
    "webos",
    "hpwos",
    "kaios",
    "symbian",
    "maemo",
    "meego",
    "opera mini",
    "opera mobi",
    "iemobile",
    // Consoles and TVs whose browsers name a desktop OS they cannot run downloads for:
    // an Xbox claims Windows NT/Win64, and HbbTV/smart-TV browsers claim Linux.
    "xbox",
    "hbbtv",
    "smart-tv",
    "smarttv",
    // An Apple TV claims "like Mac OS X" and e-readers and older TVs claim Linux, naming
    // no CPU at all, so without these they would read as a Mac or Linux x64 desktop.
    "appletv",
    "apple tv",
    "kindle",
    "kobo",
    "viera",
    "netcast",
    // A car, a VR headset and CE-HTML/NetTV televisions name a desktop system too: a
    // Tesla and the Quest's OculusBrowser claim Linux x86_64, and those TVs claim
    // Linux or Windows, but none of them can run a desktop download.
    "tesla",
    "oculusbrowser",
    "ce-html",
    "nettv",
    // More televisions and an e-reader claim Linux naming no desktop CPU at all, so
    // without these they would read as a Linux x64 desktop: Sharp Aquos, Hisense
    // VIDAA and Sony Bravia TVs, and the PocketBook reader.
    "aquos",
    "vidaa",
    "bravia",
    "pocketbook",
    // Amazon's Silk browser only runs on Fire devices, yet its desktop view claims
    // X11 Linux x86_64 and the first Kindle Fire claimed a Macintosh; a Cast receiver
    // (CrKey) and an embedded WPE WebKit set-top box claim Linux x86_64 too. None of
    // them can run a desktop download, whatever system they name.
    "silk/",
    "crkey/",
    " wpe",
    // Embedded TV runtimes claim X11 Linux x86_64 too: YouTube's Cobalt (on its
    // Starboard porting layer), Comcast's Firebolt app platform and TiVo OS run on
    // televisions and set-top boxes, not on a desktop that could use a download.
    "cobalt/",
    "starboard/",
    "firebolt/",
    "comcastappplatform",
    "tivoos/",
    // Vizio SmartCast and Philips televisions, Roku players and Chromecast receivers
    // claim Linux (often x86_64) too, but they are televisions and streaming sticks,
    // not desktops that could run a download.
    "smartcast",
    "roku",
    "chromecast",
    // LG spells webOS with a zero in some television agents ("Web0S"), so the
    // "webos" above misses them; HarmonyOS and Sailfish phones and the NetFront
    // embedded browser name Linux too, and none of them runs a desktop download.
    "web0s",
    "harmonyos",
    "sailfish",
    "netfront",
    // An Apple Watch claims "like Mac OS X" naming no CPU, so it would read as a Mac
    // x64 desktop; Fuchsia (Nest Hub), postmarketOS phones and the Espial television
    // browser name Linux too, and none of them runs a desktop download.
    "apple watch",
    "fuchsia",
    "postmarketos",
    "espial",
    // Nook and Tolino e-readers, the ANT Galio television browser and LuneOS
    // phones name Linux too, and none of them runs a desktop download.
    "nook",
    "tolino",
    "antgalio",
    "luneos",
    // Boox, reMarkable and Supernote e-ink tablets and WhaleOS televisions
    // name Linux too, and none of them runs a desktop download.
    "boox",
    "remarkable",
    "supernote",
    "whaleos",
    // Vewd, Foxxum, NetRange and Orsay smart-television platforms name
    // Linux too, and none of them runs a desktop download.
    "vewd",
    "foxxum",
    "netrange",
    "orsay",
    // Ekioh and Oregan television browsers and Zeasn and Vestel smart-TV
    // platforms name Linux too, and none of them runs a desktop download.
    "ekioh",
    "oregan",
    "zeasn",
    "vestel",
    // Enigma2 satellite receivers (Dreambox, Vuplus and OpenPLi images)
    // name Linux too, and none of them runs a desktop download.
    "enigma2",
    "dreambox",
    "vuplus",
    "openpli",
    // Grundig, Loewe, Toshiba REGZA and Bang & Olufsen BeoVision
    // televisions name Linux too, and none of them runs a desktop download.
    "grundig",
    "loewe",
    "regza",
    "beovision",
    // Metz, Blaupunkt, Telefunken and Hitachi televisions name
    // Linux too, and none of them runs a desktop download.
    "metz",
    "telefunken",
    "hitachi",
    // Sanyo, Emerson, Funai and Magnavox televisions name Linux too, and
    // none of them runs a desktop download.
    "sanyo",
    "emerson",
    "funai",
    "magnavox",
    // JVC, Skyworth, Changhong and Konka televisions name Linux too, and
    // none of them runs a desktop download.
    "jvc",
    "skyworth",
    "changhong",
    "konka",
    // Thomson, Insignia, Seiki and Westinghouse televisions name Linux
    // too, and none of them runs a desktop download.
    "thomson",
    "insignia",
    "seiki",
    "westinghouse",
    // Haier, Polaroid, Sceptre and Proscan televisions name Linux
    // too, and none of them runs a desktop download.
    "haier",
    "polaroid",
    "sceptre",
    "proscan",
    // Dynex, Apex, Coby and Curtis televisions name Linux too, and
    // none of them runs a desktop download.
    "dynex",
    "apex",
    "coby",
    "curtis",
    // Element, Furrion, Sansui and Supersonic televisions name Linux
    // too, and none of them runs a desktop download.
    "element",
    "furrion",
    "sansui",
    "supersonic",
    // Naxa, Pyle, Craig and SunBrite televisions name Linux too, and
    // none of them runs a desktop download.
    "naxa",
    "pyle",
    "craig",
    "sunbrite",
    // Hisense, Vizio, Panasonic and Toshiba televisions name Linux
    // by brand too (their platform names above do not always appear),
    // and none of them runs a desktop download.
    "hisense",
    "vizio",
    "panasonic",
    "toshiba",
    // Samsung, TCL, Xiaomi and Philips televisions name Linux by
    // brand too (their platform names above do not always appear),
    // and none of them runs a desktop download.
    "samsung",
    "tcl",
    "xiaomi",
    "philips",
    // Sony, Sharp, Pioneer and Zenith televisions name Linux by
    // brand too (their Bravia/Aquos line names above do not always
    // appear), and none of them runs a desktop download.
    "sony",
    "sharp",
    "pioneer",
    "zenith",
    // Akai, Daewoo, Mitsubishi and Onida televisions name Linux by
    // brand too, and none of them runs a desktop download.
    "akai",
    "daewoo",
    "mitsubishi",
    "onida",
    // LeEco, Coocaa, FFalcon and Koryo televisions name Linux by
    // brand too, and none of them runs a desktop download.
    "leeco",
    "coocaa",
    "ffalcon",
    "koryo",
    // Finlux, Digihome, Videocon and Micromax televisions name Linux by
    // brand too, and none of them runs a desktop download.
    "finlux",
    "digihome",
    "videocon",
    "micromax",
    // Salora, Nordmende, Reflexion and TechniSat televisions name Linux by
    // brand too, and none of them runs a desktop download.
    "salora",
    "reflexion",
    "technisat",
    // Cello, Luxor, Logik and Medion televisions name Linux by
    // brand too, and none of them runs a desktop download.
    "cello",
    "luxor",
    "logik",
    "medion",
    // Bush, Alba, Goodmans and Ferguson televisions name Linux by
    // brand too, and none of them runs a desktop download.
    "bush",
    "alba",
    "goodmans",
    "ferguson",
    // Tevion, Dyon, Xoro and Kendo televisions name Linux by
    // brand too, and none of them runs a desktop download.
    "tevion",
    "dyon",
    "xoro",
    "kendo",
    // Kogan, Bauhn, Vivax and Englaon televisions name Linux by
    // brand too, and none of them runs a desktop download.
    "kogan",
    "bauhn",
    "vivax",
    "englaon",
    // Linsar, Veon, Kivi and Bravis televisions name Linux by
    // brand too, and none of them runs a desktop download.
    "linsar",
    "veon",
    "kivi",
    "bravis",
    // Andersson, Sencor, Gogen and Erisson televisions name Linux by
    // brand too, and none of them runs a desktop download.
    "andersson",
    "sencor",
    "gogen",
    "erisson",
    // Beko, Arcelik, Orion and UMC televisions name Linux by
    // brand too, and none of them runs a desktop download.
    "beko",
    "arcelik",
    "orion",
    "umc",
    // Celcus, Sandstrom, Matsui and Technika televisions name Linux by
    // brand too, and none of them runs a desktop download.
    "celcus",
    "sandstrom",
    "matsui",
    "technika",
    // Sylvania, Jensen, Axxera and Connexx televisions name Linux by
    // brand too, and none of them runs a desktop download.
    "sylvania",
    "jensen",
    "axxera",
    "connexx",
    // Profilo, Regal, Schaub and Graetz televisions name Linux by
    // brand too, and none of them runs a desktop download.
    "profilo",
    "regal",
    "schaub",
    "graetz",
    // Axen, Onvo, Sunny and Dijitsu televisions name Linux by
    // brand too, and none of them runs a desktop download.
    "axen",
    "onvo",
    "sunny",
    "dijitsu",
    // Nevir, Engel, TDSystems and Airis televisions name Linux by
    // brand too, and none of them runs a desktop download.
    "nevir",
    "engel",
    "tdsystems",
    "airis",
    // Woxter, Prixton, Vieta and Grunkel televisions name Linux by
    // brand too, and none of them runs a desktop download.
    "woxter",
    "prixton",
    "vieta",
    "grunkel",
    // Philco, Semp, AOC and Britania televisions name Linux by
    // brand too, and none of them runs a desktop download.
    "philco",
    "semp",
    "aoc",
    "britania",
    // Gradiente, CCE, Positivo and Multilaser televisions name Linux by
    // brand too, and none of them runs a desktop download.
    "gradiente",
    "cce",
    "positivo",
    "multilaser",
    // Aiwa, Elgin, Mondial and Amvox televisions name Linux by
    // brand too, and none of them runs a desktop download.
    "aiwa",
    "elgin",
    "mondial",
    "amvox",
    // Lenoxx, Foston, Intelbras and Aquario televisions/TV boxes name
    // Linux by brand too, and none of them runs a desktop download.
    "lenoxx",
    "foston",
    "intelbras",
    "aquario",
    // Visiontec, Greatek, Tomate and Lehmox televisions/TV boxes name
    // Linux by brand too, and none of them runs a desktop download.
    "visiontec",
    "greatek",
    "tomate",
    "lehmox",
    // Hyundai, Maxwell, Starlight and Allview televisions name Linux
    // by brand too, and none of them runs a desktop download.
    "hyundai",
    "maxwell",
    "starlight",
    "allview",
    // Supra, Rolsen, Hanseatic and Hartens televisions name Linux
    // by brand too, and none of them runs a desktop download.
    "supra",
    "rolsen",
    "hanseatic",
    "hartens",
    // Brandt, Oceanic, Tokai and Akura televisions name Linux
    // by brand too, and none of them runs a desktop download.
    "brandt",
    "oceanic",
    "tokai",
    "akura",
    // Akira, Ergo, Harper and Prestigio televisions name Linux
    // by brand too, and none of them runs a desktop download.
    "akira",
    "ergo",
    "harper",
    "prestigio",
    // Mystery, Digma, Gazer and DEXP televisions name Linux
    // by brand too, and none of them runs a desktop download.
    "mystery",
    "digma",
    "gazer",
    "dexp",
    // Vitek, Shivaki, Horizont and Vityaz televisions name Linux
    // by brand too, and none of them runs a desktop download.
    "vitek",
    "shivaki",
    "horizont",
    "vityaz",
    // Rubin, Novex, Irbis and Asano televisions name Linux
    // by brand too, and none of them runs a desktop download.
    "rubin",
    "novex",
    "irbis",
    "asano",
    // BBK, Soundmax, Fusion and Cameron televisions name Linux
    // by brand too, and none of them runs a desktop download.
    "bbk",
    "soundmax",
    "fusion",
    "cameron",
    // Elenberg, Trony, Condor and Mastertech televisions name Linux
    // by brand too, and none of them runs a desktop download.
    "elenberg",
    "trony",
    "condor",
    "mastertech",
    // ChiQ, Kodak, Realme and OnePlus televisions name Linux
    // by brand too, and none of them runs a desktop download.
    "chiq",
    "kodak",
    "realme",
    "oneplus",
    // Motorola, Nokia, Honor and Infinix televisions name Linux
    // by brand too, and none of them runs a desktop download.
    "nokia",
    "honor",
    "infinix",
    // Tecno, Itel, Vivo and Oppo televisions name Linux
    // by brand too, and none of them runs a desktop download.
    "tecno",
    "itel",
    "vivo",
    "oppo",
    // ZTE, Gionee, Lava and Intex televisions name Linux
    // by brand too, and none of them runs a desktop download.
    "zte",
    "gionee",
    "lava",
    "intex",
    // Karbonn, Xolo, Spice and Coolpad televisions name Linux
    // by brand too, and none of them runs a desktop download.
    "karbonn",
    "xolo",
    "spice",
    "coolpad",
    // Celkon, iBall, Swipe and Meizu televisions name Linux
    // by brand too, and none of them runs a desktop download.
    "celkon",
    "iball",
    "swipe",
    "meizu",
    // Nubia, Blackview, Ulefone and Doogee televisions name Linux
    // by brand too, and none of them runs a desktop download.
    "nubia",
    "blackview",
    "ulefone",
    "doogee",
    // Oukitel, Cubot, Umidigi and Elephone devices name Linux
    // by brand too, and none of them runs a desktop download.
    "cubot",
    "umidigi",
    "elephone",
    // Vernee, Smartisan, Wiko and Archos devices name Linux
    // by brand too, and none of them runs a desktop download.
    "vernee",
    "smartisan",
    "wiko",
    "archos",
    // ZUK, Qiku, Homtom and Unihertz devices name Linux
    // by brand too, and none of them runs a desktop download.
    "zuk",
    "qiku",
    "homtom",
    "unihertz",
    // Leagoo, Bluboo, Uhans and Kingzone devices name Linux
    // by brand too, and none of them runs a desktop download.
    "leagoo",
    "bluboo",
    "uhans",
    "kingzone",
    // Maze, Kyocera, Sonim and Crosscall devices name Linux
    // by brand too, and none of them runs a desktop download.
    "maze",
    "kyocera",
    "sonim",
    "crosscall",
    // RugGear, Nomu, Hotwav and Fossibot devices name Linux
    // by brand too, and none of them runs a desktop download.
    "ruggear",
    "nomu",
    "hotwav",
    "fossibot",
    // AGM, iiiF150, Oscal and BlackShark devices name Linux
    // by brand too, and none of them runs a desktop download.
    "agm",
    "iiif150",
    "oscal",
    "blackshark",
    // RedMagic, iQOO, Fairphone and Huawei devices name Linux
    // by brand too, and none of them runs a desktop download.
    "redmagic",
    "iqoo",
    "fairphone",
    "huawei",
    // Xperia, Poco, Redmi and Galaxy devices name Linux
    // by line too, and none of them runs a desktop download.
    "xperia",
    "poco",
    "redmi",
    "galaxy",
    // Pixel, Zenfone, Razr and Yota devices name Linux
    // by line too, and none of them runs a desktop download.
    "pixel",
    "zenfone",
    "razr",
    "yota",
    // Camon, Pova, Phantom and ThinkPhone devices name Linux
    // by line too, and none of them runs a desktop download.
    "camon",
    "pova",
    "phantom",
    "thinkphone",
    // Spark, Reno, Narzo and Civi devices name Linux
    // by line too, and none of them runs a desktop download.
    "spark",
    "reno",
    "narzo",
    "civi",
    // Nord, Nova, Moto and Lumia devices name Linux
    // by line too, and none of them runs a desktop download.
    "nord",
    "nova",
    "moto",
    "lumia",
    // Arrows, Digno, Basio and Torque devices name Linux
    // by line too, and none of them runs a desktop download.
    "arrows",
    "digno",
    "basio",
    "torque",
    // Rakuten, Alcatel, Fujitsu and Casio devices name Linux
    // by brand too, and none of them runs a desktop download.
    "rakuten",
    "alcatel",
    "fujitsu",
    "casio",
    // HTC, Essential, Vertu and Palm devices name Linux
    // by brand too, and none of them runs a desktop download.
    "htc",
    "essential",
    "vertu",
    "palm",
    // Wileyfox, Kazam, Yezz and Logicom devices name Linux
    // by brand too, and none of them runs a desktop download.
    "wileyfox",
    "kazam",
    "yezz",
    "logicom",
    // Symphony, Walton, Techwood and Schneider devices name Linux
    // by brand too, and none of them runs a desktop download.
    "symphony",
    "walton",
    "techwood",
    "schneider",
    // myPhone, Hammer, MaxCom and Evolveo devices name Linux
    // by brand too, and none of them runs a desktop download.
    "myphone",
    "hammer",
    "maxcom",
    "evolveo",
    // Nioh, Kruger, Manta and Overmax devices name Linux
    // by brand too, and none of them runs a desktop download.
    "nioh",
    "kruger",
    "manta",
    "overmax",
    // Vonino, GoClever, Modecom and Nabi devices name Linux
    // by brand too, and none of them runs a desktop download.
    "vonino",
    "goclever",
    "modecom",
    "nabi",
    // DragonTouch, Azpen, Contixo and Vankyo devices name Linux
    // by brand too, and none of them runs a desktop download.
    "dragontouch",
    "azpen",
    "contixo",
    "vankyo",
    // Fusion5, Ematic, iView and Nextbook devices name Linux
    // by brand too, and none of them runs a desktop download.
    "ematic",
    "iview",
    "nextbook",
    // NuVision, LeapFrog, Kurio and Lexibook devices name Linux
    // by brand too, and none of them runs a desktop download.
    "nuvision",
    "leapfrog",
    "kurio",
    "lexibook",
    // Digiland, ViewSonic, TrekStor and Denver devices name Linux
    // by brand too, and none of them runs a desktop download.
    "digiland",
    "viewsonic",
    "trekstor",
    "denver",
    // Ramos, Onda, Ainol and Alldocube devices name Linux
    // by brand too, and none of them runs a desktop download.
    "ramos",
    "onda",
    "ainol",
    "alldocube",
    // PiPO, Ployer, Colorfly and Vido devices name Linux
    // by brand too, and none of them runs a desktop download.
    "pipo",
    "ployer",
    "colorfly",
    "vido",
    // Chuwi, Teclast, Jumper and Voyo devices name Linux
    // by brand too, and none of them runs a desktop download.
    "chuwi",
    "teclast",
    "jumper",
    "voyo",
    // Headwolf, Xgody, Yestel and Doro devices name Linux
    // by brand too, and none of them runs a desktop download.
    "headwolf",
    "xgody",
    "yestel",
    "doro",
    // Emporia, Gigaset, Brondi and Switel devices name Linux
    // by brand too, and none of them runs a desktop download.
    "emporia",
    "gigaset",
    "brondi",
    // Bea-fon, Audioline, Telme and Mudita devices name Linux
    // by brand too, and none of them runs a desktop download.
    "bea-fon",
    "audioline",
    "telme",
    "mudita",
    // Punkt, Shiftphone, Teracube and Volla devices name Linux
    // by brand too, and none of them runs a desktop download.
    "punkt",
    "shiftphone",
    "teracube",
    "volla",
    // UBports, Mobian, Lomiri and Phosh devices name Linux
    // too, and none of them runs a desktop download.
    "ubports",
    "mobian",
    "lomiri",
    "phosh",
    // Purism, Librem, PinePhone and Pine64 devices name Linux
    // too, and none of them runs a desktop download.
    "purism",
    "librem",
    "pinephone",
    "pine64",
    // Droidian, NemoMobile, PlasmaMobile and AsteroidOS devices name Linux
    // too, and none of them runs a desktop download.
    "droidian",
    "nemomobile",
    "plasmamobile",
    "asteroidos",
    // Replicant, Halium, OpenMoko and LineageOS devices name Linux
    // too, and none of them runs a desktop download.
    "replicant",
    "halium",
    "openmoko",
    "lineageos",
    // GrapheneOS, CalyxOS, iodéOS and DivestOS devices name Linux
    // too, and none of them runs a desktop download.
    "grapheneos",
    "iodéos",
    "divestos",
    // ArrowOS, crDroid, PixelExperience and OmniROM devices name
    // Linux too, and none of them runs a desktop download.
    "arrowos",
    "crdroid",
    "omnirom",
    // Havoc-OS, BlissROMs, DerpFest and SuperiorOS devices name
    // Linux too, and none of them runs a desktop download.
    "blissroms",
    "derpfest",
    "superioros",
    // EvolutionX, ProjectElixir, AwakenOS and CorvusOS devices name
    // Linux too, and none of them runs a desktop download.
    "evolutionx",
    "projectelixir",
    "awakenos",
    // NusantaraROM, AncientOS, CherishOS and SparkOS devices name
    // Linux too, and none of them runs a desktop download.
    "ancientos",
    "cherishos",
    // VoltageOS, RisingOS, PixelOS and AlphaDroid devices name
    // Linux too, and none of them runs a desktop download.
    "voltageos",
    "risingos",
    "alphadroid",
    // DotOS, RevengeOS, AOSiP and ResurrectionRemix devices name
    // Linux too, and none of them runs a desktop download.
    "dotos",
    "revengeos",
    "aosip",
    "resurrectionremix",
    // AICP, DirtyUnicorns, CarbonROM and Bootleggers devices name
    // Linux too, and none of them runs a desktop download.
    "aicp",
    "dirtyunicorns",
    "carbonrom",
    "bootleggers",
    // Nameless, AOSPA, SlimROMs and MoKee devices name Linux
    // too, and none of them runs a desktop download.
    "nameless",
    "aospa",
    "slimroms",
    "mokee",
    // SyberiaOS, OctaviOS, LegionOS and ShapeShiftOS devices name
    // Linux too, and none of them runs a desktop download.
    "syberiaos",
    "legionos",
    "shapeshiftos",
    // StagOS, PotatoOS, KangOS and RiceDroid devices name
    // Linux too, and none of them runs a desktop download.
    "stagos",
    "potatoos",
    "kangos",
    "ricedroid",
    // CipherOS, FluidOS, BananaDroid and Matrixx devices name
    // Linux too, and none of them runs a desktop download.
    "cipheros",
    "fluidos",
    "bananadroid",
    "matrixx",
    // HyperOS, MIUI, OneUI and ColorOS devices name Linux too,
    // and none of them runs a desktop download.
    "hyperos",
    "miui",
    "oneui",
    "coloros",
    // OxygenOS, FuntouchOS, MagicOS and RealmeUI devices name Linux
    // too, and none of them runs a desktop download.
    "oxygenos",
    "magicos",
    // NothingOS, ZenUI, EMUI and Flyme devices name Linux too,
    // and none of them runs a desktop download.
    "nothingos",
    "zenui",
    "emui",
    "flyme",
    // OriginOS, HiOS, ZUI and SmartisanOS devices name Linux too,
    // and none of them runs a desktop download.
    "originos",
    "hios",
    "zui",
    // NubiaUI, AmigoOS, YunOS and LewaOS devices name Linux too,
    // and none of them runs a desktop download.
    "amigoos",
    "yunos",
    "lewaos",
    // FireOS, HydrogenOS, MyOS and JoyUI devices name Linux too,
    // and none of them runs a desktop download.
    "fireos",
    "hydrogenos",
    "myos",
    "joyui",
    // XOS, MagicUI, CyanogenOS and MonsterUI devices name Linux too,
    // and none of them runs a desktop download.
    "xos",
    "magicui",
    "cyanogenos",
    "monsterui",
    // Murena, BlissPop, PixysOS and XDroid devices name Linux too,
    // and none of them runs a desktop download.
    "murena",
    "blisspop",
    "pixysos",
    "xdroid",
    // ExTHMUI, ParanoidAndroid, ValidusOS and TipsyOS devices name
    // Linux too, and none of them runs a desktop download.
    "exthmui",
    "validusos",
    "tipsyos",
    // Beanstalk, TeslaOS, LiquidSmooth and Vanir devices name Linux
    // too, and none of them runs a desktop download.
    "beanstalk",
    "liquidsmooth",
    "vanir",
    // AOKP, PureNexus, XenonHD and HalogenOS devices name Linux too,
    // and none of them runs a desktop download.
    "aokp",
    "purenexus",
    "xenonhd",
    "halogenos",
    // PixelPlusUI, InfinityX, AfterlifeOS and NusantaraProject devices
    // name Linux too, and none of them runs a desktop download.
    "infinityx",
    "afterlifeos",
    // LMODroid, YAAP, SailfishOS and UbuntuTouch devices name Linux
    // too, and none of them runs a desktop download.
    "lmodroid",
    "yaap",
    "ubuntutouch",
    // AxionOS, FuriOS, CloverProject and EternityOS devices name Linux
    // too, and none of them runs a desktop download.
    "axionos",
    "furios",
    "cloverproject",
    "eternityos",
    // iodéOS, CopperheadOS, HavocOS and MistOS devices name Linux too,
    // and none of them runs a desktop download.
    "iodeos",
    "copperheados",
    "mistos",
    // ProtonAOSP, StatiXOS, AOSPExtended and DroidOnTime devices name
    // Linux too, and none of them runs a desktop download.
    "protonaosp",
    "aospextended",
    "droidontime",
    // ElixirOS, ZenXOS, PalladiumOS and GenesisOS devices name Linux too,
    // and none of them runs a desktop download.
    "elixiros",
    "palladiumos",
    "genesisos",
    // PACROM, LiquidRemix, RebootOS and PixelExperience devices name Linux
    // too, and none of them runs a desktop download.
    "pacrom",
    "liquidremix",
    "rebootos",
    // ColtOS, FireHound, ViperOS and GroundZero devices name Linux too,
    // and none of them runs a desktop download.
    "coltos",
    "firehound",
    "viperos",
    "groundzero",
    // Havoc, Corvus, Octavi and Nusantara devices name Linux too,
    // and none of them runs a desktop download.
    "havoc",
    "corvus",
    "octavi",
    "nusantara",
    // TequilaOS, Sakura, MikuUI and Descendant devices name Linux
    // too, and none of them runs a desktop download.
    "tequilaos",
    "mikuui",
    "descendant",
    // WaveOS, NitrogenOS, DroidX and CrownOS devices name Linux
    // too, and none of them runs a desktop download.
    "waveos",
    "nitrogenos",
    "droidx",
    "crownos",
    // ExtendedUI, HorizonDroid, PixelBlaster and Project404 devices name Linux
    // too, and none of them runs a desktop download.
    "extendedui",
    "horizondroid",
    "project404",
    // GZOSP, CandyROMs, BrokenOS and HexagonROM devices name Linux too,
    // and none of them runs a desktop download.
    "gzosp",
    "candyroms",
    "brokenos",
    "hexagonrom",
    // BlazeOS, RiceDroid, BlissOS and UnicornOS devices name Linux too,
    // and none of them runs a desktop download.
    "blazeos",
    "blissos",
    "unicornos",
    // ZenithOS, PixelDust, ChromaROM and BrokenROM devices name Linux too,
    // and none of them runs a desktop download.
    "chromarom",
    "brokenrom",
    // CyanogenMod, NamelessROM, MahdiROM and ExodusROM devices name Linux too,
    // and none of them runs a desktop download.
    "cyanogenmod",
    "mahdirom",
    "exodusrom",
    // SlimKat, Temasek, GummyROM and PurityROM devices name Linux too,
    // and none of them runs a desktop download.
    "slimkat",
    "temasek",
    "gummyrom",
    "purityrom",
    // TouchWiz, GraceUX, MyUI and ROG UI devices name Linux too,
    // and none of them runs a desktop download.
    "touchwiz",
    "graceux",
    "myui",
    "rog ui",
    // MotoBlur, HTC Sense, Optimus UI and Timescape devices name Linux too,
    // and none of them runs a desktop download.
    "optimus ui",
    "timescape",
    // LG UX, Dell Stage, Acer UI and Vibe UI devices name Linux too,
    // and none of them runs a desktop download.
    "lg ux",
    "dell stage",
    "acer ui",
    "vibe ui",
    // MiFavor, Cool UI, Amigo UI and Nubia UI devices name Linux too,
    // and none of them runs a desktop download.
    "mifavor",
    "cool ui",
    "amigo ui",
    // Xperia UI, Emotion UI, itelOS and Baidu OS devices name Linux too,
    // and none of them runs a desktop download.
    "emotion ui",
    "baidu os",
    // LeWa OS, Funtouch, One UI and Magic UI devices name Linux too,
    // and none of them runs a desktop download.
    "lewa os",
    "funtouch",
    "one ui",
    "magic ui",
    // Yun OS, Hydrogen OS, AliOS and TencentOS devices name Linux too,
    // and none of them runs a desktop download.
    "yun os",
    "hydrogen os",
    "alios",
    "tencentos",
    // 360 OS, BlueOS, Ubuntu Touch and Plasma Mobile devices name Linux too,
    // and none of them runs a desktop download.
    "360 os",
    "blueos",
    "ubuntu touch",
    "plasma mobile",
    // Wear OS watches and Fire OS tablets name Linux, and tvOS and
    // visionOS claim Mac OS X; none of them runs a desktop download.
    "wear os",
    "tvos",
    "fire os",
    "visionos",
    // watchOS, audioOS, bridgeOS and HomePod agents claim Mac OS X
    // naming no desktop CPU, and none of them runs a desktop download.
    "watchos",
    "audioos",
    "bridgeos",
    "homepod",
    // CarPlay, Echo Show, Google TV and Meta Portal agents name Mac OS X
    // or Linux, and none of them runs a desktop download.
    "carplay",
    "echo show",
    "google tv",
    "meta portal",
    // HoloLens claims Windows NT/Win64, and Magic Leap, Nest Hub and
    // Fire TV agents name Linux, but none of them runs a desktop download.
    "hololens",
    "magic leap",
    "nest hub",
    "fire tv",
    // Fitbit, Garmin, Amazfit and TicWatch agents name Linux, but none of
    // them runs a desktop download.
    "fitbit",
    "garmin",
    "amazfit",
    "ticwatch",
    // Withings, Polar, Suunto and COROS watch agents name Linux, but none
    // of them runs a desktop download.
    "withings",
    "polar/",
    "suunto",
    "coros",
    // Wahoo, Whoop, Oura and Hammerhead fitness-device agents name Linux,
    // but none of them runs a desktop download.
    "wahoo",
    "whoop",
    "oura/",
    // Peloton, Tonal, Hydrow and NordicTrack fitness-equipment agents
    // name Linux, but none of them runs a desktop download.
    "peloton",
    "hydrow",
    // Echelon, iFit, ProForm and Bowflex fitness-equipment agents name
    // Linux, but none of them runs a desktop download.
    "echelon",
    "proform",
    "bowflex",
    // Schwinn, Nautilus, Precor and Technogym fitness-equipment agents name
    // Linux, but none of them runs a desktop download.
    "schwinn",
    "nautilus",
    "precor",
    "technogym",
    // LifeFitness, StarTrac, Cybex and HammerStrength fitness-equipment
    // agents name Linux, but none of them runs a desktop download.
    "lifefitness",
    "startrac",
    "cybex",
    // OctaneFitness, SportsArt, TrueFitness and Woodway fitness-equipment
    // agents name Linux, but none of them runs a desktop download.
    "octanefitness",
    "sportsart",
    "truefitness",
    "woodway",
    // MatrixFitness, SpiritFitness, Landice and BodySolid fitness-equipment
    // agents name Linux, but none of them runs a desktop download.
    "matrixfitness",
    "spiritfitness",
    "landice",
    "bodysolid",
    // HorizonFitness, SoleFitness, VisionFitness and FreeMotion
    // fitness-equipment agents name Linux, but none of them runs a
    // desktop download.
    "horizonfitness",
    "solefitness",
    "visionfitness",
    "freemotion",
    // Keiser, StairMaster, Concept2 and AssaultFitness fitness-equipment
    // agents name Linux, but none of them runs a desktop download.
    "keiser",
    "stairmaster",
    "concept2",
    "assaultfitness",
    // WaterRower, Ergatta, Aviron and TempoFit fitness-equipment
    // agents name Linux, but none of them runs a desktop download.
    "waterrower",
    "ergatta",
    "aviron",
    "tempofit",
    // Speediance, Vitruvian, CLMBR and CAROLBike fitness-equipment
    // agents name Linux, but none of them runs a desktop download.
    "speediance",
    "vitruvian",
    "clmbr",
    "carolbike",
    // Kabata, OxeFit, Voltra and Ancore fitness-equipment
    // agents name Linux, but none of them runs a desktop download.
    "kabata",
    "oxefit",
    "voltra",
    "ancore",
    // Tonal, iFIT, Eleiko and RogueFitness fitness-equipment
    // agents name Linux, but none of them runs a desktop download.
    "tonal",
    "ifit",
    "eleiko",
    "roguefitness",
    // Wattbike, StagesCycling, RepFitness and TitanFitness fitness-equipment
    // agents name Linux, but none of them runs a desktop download.
    "wattbike",
    "stagescycling",
    "repfitness",
    "titanfitness",
    // VulcanStrength, FringeSport, BellsOfSteel and Sorinex fitness-equipment
    // agents name Linux, but none of them runs a desktop download.
    "vulcanstrength",
    "fringesport",
    "bellsofsteel",
    "sorinex",
    // Xterra, SunnyHealth, Marcy and GoldsGym fitness-equipment
    // agents name Linux, but none of them runs a desktop download.
    "xterra",
    "marcy",
    "goldsgym",
    // BodyCraft, InspireFitness, Powertec and ValorFitness fitness-equipment
    // agents name Linux, but none of them runs a desktop download.
    "bodycraft",
    "inspirefitness",
    "powertec",
    "valorfitness",
    // HoistFitness, TuffStuff, YorkBarbell and CAPBarbell fitness-equipment
    // agents name Linux, but none of them runs a desktop download.
    "hoistfitness",
    "tuffstuff",
    "yorkbarbell",
    "capbarbell",
    // Ironmaster, Weider, Hampton and Ivanko fitness-equipment
    // agents name Linux, but none of them runs a desktop download.
    "ironmaster",
    "weider",
    "hampton",
    "ivanko",
    // Pendlay, AgainFaster, PRxPerformance and GetRXd fitness-equipment
    // agents name Linux, but none of them runs a desktop download.
    "pendlay",
    "againfaster",
    "prxperformance",
    "getrxd",
    // Werksan, Uesaka, Zhangkong and Leoko fitness-equipment
    // agents name Linux, but none of them runs a desktop download.
    "werksan",
    "uesaka",
    "zhangkong",
    "leoko",
    // BullFitness, AmericanBarbell, TexasStrengthSystems and WatsonFitness fitness-equipment
    // agents name Linux, but none of them runs a desktop download.
    "bullfitness",
    "americanbarbell",
    "texasstrengthsystems",
    "watsonfitness",
    // Gym80, Panatta, AtlantisStrength and ArsenalStrength fitness-equipment
    // agents name Linux, but none of them runs a desktop download.
    "gym80",
    "panatta",
    "atlantisstrength",
    "arsenalstrength",
    // PrimeFitness, EscapeFitness, Merrithew and BalancedBody fitness-equipment
    // agents name Linux, but none of them runs a desktop download.
    "primefitness",
    "escapefitness",
    "merrithew",
    "balancedbody",
    // StottPilates, PeakPilates, GratzPilates and AlignPilates fitness-equipment
    // agents name Linux, but none of them runs a desktop download.
    "stottpilates",
    "peakpilates",
    "gratzpilates",
    "alignpilates",
    // FletcherPilates, RomanasPilates, PowerPilates and PilatesCenter fitness-equipment
    // agents name Linux, but none of them runs a desktop download.
    "fletcherpilates",
    "romanaspilates",
    "powerpilates",
    "pilatescenter",
    // LagreeFitness, Solidcore, ClubPilates and PureBarre fitness-equipment
    // agents name Linux, but none of them runs a desktop download.
    "lagreefitness",
    "solidcore",
    "clubpilates",
    "purebarre",
    // Orangetheory, F45Training, SoulCycle and CycleBar fitness-equipment
    // agents name Linux, but none of them runs a desktop download.
    "orangetheory",
    "f45training",
    "soulcycle",
    "cyclebar",
    // Barrys, TitleBoxing, BurnBootCamp and CrunchFitness fitness-equipment
    // agents name Linux, but none of them runs a desktop download.
    "barrys",
    "titleboxing",
    "burnbootcamp",
    "crunchfitness",
    // PlanetFitness, AnytimeFitness, Equinox and LAFitness fitness-equipment
    // agents name Linux, but none of them runs a desktop download.
    "planetfitness",
    "anytimefitness",
    "equinox",
    "lafitness",
    // 24HourFitness, LifeTimeFitness, BlinkFitness and EOSFitness fitness-equipment
    // agents name Linux, but none of them runs a desktop download.
    "24hourfitness",
    "lifetimefitness",
    "blinkfitness",
    "eosfitness",
    // SnapFitness, RetroFitness, UFCGym and WorkoutAnytime fitness-equipment
    // agents name Linux, but none of them runs a desktop download.
    "snapfitness",
    "retrofitness",
    "ufcgym",
    "workoutanytime",
    // PureGym, Gymbox, VirginActive and DavidLloyd fitness-equipment
    // agents name Linux, but none of them runs a desktop download.
    "puregym",
    "gymbox",
    "virginactive",
    "davidlloyd",
    // NuffieldHealth, Bannatyne, FitnessFirst and TheGymGroup fitness-equipment
    // agents name Linux, but none of them runs a desktop download.
    "nuffieldhealth",
    "bannatyne",
    "fitnessfirst",
    "thegymgroup",
    // WorldGym, PowerhouseGym, IronGym and Metroflex fitness-equipment
    // agents name Linux, but none of them runs a desktop download.
    "worldgym",
    "powerhousegym",
    "irongym",
    "metroflex",
    // ChuzeFitness, VasaFitness, TruFit and FitnessConnection fitness-equipment
    // agents name Linux, but none of them runs a desktop download.
    "chuzefitness",
    "vasafitness",
    "trufit",
    "fitnessconnection",
    // GoodLifeFitness, Fit4Less, FitnessWorld and ClubFitness fitness-equipment
    // agents name Linux, but none of them runs a desktop download.
    "fit4less",
    "fitnessworld",
    "clubfitness",
    // SmartFit, BlueFit, Selfit and Bodytech fitness-equipment
    // agents name Linux, but none of them runs a desktop download.
    "smartfit",
    "bluefit",
    "selfit",
    "bodytech",
    // BioRitmo, Panobianco, JustFit and UltraAcademia fitness-equipment
    // agents name Linux, but none of them runs a desktop download.
    "bioritmo",
    "panobianco",
    "justfit",
    "ultraacademia",
    // SkyFit, PratiqueFitness, EngenhariaDoCorpo and Gavioes fitness-equipment
    // agents name Linux, but none of them runs a desktop download.
    "skyfit",
    "pratiquefitness",
    "engenhariadocorpo",
    "gavioes",
    // RedFit, CiaAthletica, AcademiaFormula and RunnerAcademia
    // fitness-equipment agents name Linux, but none of them runs a
    // desktop download.
    "redfit",
    "ciaathletica",
    "academiaformula",
    "runneracademia",
    // TotalPass, Wellhub, Ironberg and Mormaii fitness-equipment
    // agents name Linux, but none of them runs a desktop download.
    "totalpass",
    "wellhub",
    "ironberg",
    "mormaii",
    // VelocityAcademia, LiveAcademia, MovaFit and NewFitAcademia
    // fitness-equipment agents name Linux, but none of them runs a
    // desktop download.
    "velocityacademia",
    "liveacademia",
    "movafit",
    "newfitacademia",
    // FitOne, EvoqueAcademia, CompanhiaAthletica and Pro3Academia
    // fitness-equipment agents name Linux, but none of them runs a
    // desktop download.
    "fitone",
    "evoqueacademia",
    "companhiaathletica",
    "pro3academia",
    // XPrimeAcademia, AllFitAcademia, FitClassAcademia and YesFitAcademia
    // fitness-equipment agents name Linux, but none of them runs a
    // desktop download.
    "xprimeacademia",
    "allfitacademia",
    "yesfitacademia",
    // IronFitAcademia, GymFitAcademia, FitLifeAcademia and
    // SportFitAcademia fitness-equipment agents name Linux, but none
    // of them runs a desktop download.
    "ironfitacademia",
    "gymfitacademia",
    "fitlifeacademia",
    "sportfitacademia",
    // PowerFitAcademia, TopFitAcademia, MaxFitAcademia and
    // StrongFitAcademia fitness-equipment agents name Linux, but none
    // of them runs a desktop download.
    "powerfitacademia",
    "topfitacademia",
    "maxfitacademia",
    "strongfitacademia",
    // UltraFitAcademia, PrimeFitAcademia, MasterFitAcademia and
    // EliteFitAcademia fitness-equipment agents name Linux, but none
    // of them runs a desktop download.
    "ultrafitacademia",
    "primefitacademia",
    "masterfitacademia",
    "elitefitacademia",
    // RoyalFitAcademia, GrandFitAcademia, MegaFitAcademia and
    // SuperFitAcademia fitness-equipment agents name Linux, but none
    // of them runs a desktop download.
    "royalfitacademia",
    "grandfitacademia",
    "megafitacademia",
    "superfitacademia",
    // EnergyFitAcademia, VitalFitAcademia, ActiveFitAcademia and
    // HealthyFitAcademia fitness-equipment agents name Linux, but none
    // of them runs a desktop download.
    "energyfitacademia",
    "vitalfitacademia",
    "activefitacademia",
    "healthyfitacademia",
    // AlphaFitAcademia, BetaFitAcademia, OmegaFitAcademia and
    // CoreFitAcademia fitness-equipment agents name Linux, but none
    // of them runs a desktop download.
    "alphafitacademia",
    "betafitacademia",
    "corefitacademia",
    // DeltaFitAcademia, GammaFitAcademia, SigmaFitAcademia and
    // ZenFitAcademia fitness-equipment agents name Linux, but none
    // of them runs a desktop download.
    "deltafitacademia",
    "gammafitacademia",
    "sigmafitacademia",
    "zenfitacademia",
    // NovaFitAcademia, PulseFitAcademia, FlexFitAcademia and
    // PeakFitAcademia fitness-equipment agents name Linux, but none
    // of them runs a desktop download.
    "pulsefitacademia",
    "flexfitacademia",
    "peakfitacademia",
    // WaveFitAcademia, StormFitAcademia, ForceFitAcademia and
    // SpeedFitAcademia fitness-equipment agents name Linux, but none
    // of them runs a desktop download.
    "wavefitacademia",
    "stormfitacademia",
    "forcefitacademia",
    "speedfitacademia",
];

/// The visitor's OS and CPU, as far as the user agent says. Phones and tablets name desktop
/// systems they cannot run downloads for (an iPhone claims "like Mac OS X", Android claims
/// Linux), so they get no platform rather than the wrong download. The same goes for a CPU the
/// downloads do not cover (32-bit ARM, POWER, s390x…): naming one is not a reason to offer x64.
/// Only a desktop that names no CPU at all reads as x64, as most Windows and Mac agents do.
pub(crate) fn platform_from_user_agent(user_agent: &str) -> Option<Platform> {
    let ua = user_agent.to_lowercase();
    if NO_PLATFORM_TOKENS.iter().any(|mobile| ua.contains(mobile)) {
        return None;
    }
    // "Win64"/"Win32"/"WinNT" without the word Windows still name a Windows desktop;
    // the consoles and headsets that claim Win64 are already turned away above.
    let os = if ua.contains("windows") || ua.contains("win64") || ua.contains("win32") || ua.contains("winnt") {
        Os::Windows
    } else if ua.contains("mac os")
        || ua.contains("macintosh")
        || ua.contains("macos")
        || ua.contains("osx")
        || ["os x ", "os x;", "os x)"].iter().any(|name| ua.contains(name))
    {
        Os::MacOs
    } else if ua.contains("freebsd") {
        Os::FreeBsd
    } else if ua.contains("linux") {
        Os::Linux
    } else {
        return None;
    };
    let arch = if ua.contains("aarch64") || ua.contains("arm64") || ua.contains("armv8") || ua.contains("armv9") {
        Arch::Arm64
    } else if ua.contains("riscv64") {
        Arch::Riscv64
    } else if ua.contains("x86_64") || ua.contains("x86-64") || ua.contains("amd64") || ua.contains("wow64") {
        // Named 64-bit x86, spelled the ways agents spell it. WOW64 is a 32-bit browser on
        // 64-bit Windows, so the machine still runs the x64 download. This comes before the
        // bare "x86" below, which "x86_64" contains.
        Arch::X64
    } else if ["i686", "i586", "i486", "i386", "ia32", "i86pc", "x86", "win32"].iter().any(|cpu| ua.contains(cpu)) {
        // A bare "x86" (no "_64", claimed above) and its older spellings name a 32-bit CPU:
        // offering the x64 default would offer a download that cannot run. "Win32" without
        // WOW64 (claimed above) is the same claim; the x86 download still runs on 64-bit
        // Windows, so erring this way never offers a download that cannot run.
        Arch::X86
    } else if ["arm", "aarch32", "riscv", "ppc", "powerpc", "s390", "mips", "sparc", "loong", "ia64", "alpha", "hppa", "parisc", "68k", "sh4", "e2k"]
        .iter()
        .any(|cpu| ua.contains(cpu))
    {
        // A named CPU with no download: no platform, not the x64 default below. "arm" alone
        // lands here because the 64-bit spellings were claimed above; what is left is 32-bit.
        return None;
    } else {
        Arch::X64
    };
    Some(Platform { os, arch })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lang_tags_come_from_the_query_in_order() {
        assert_eq!(lang_tags_from_href("https://example.test/?lang=ru"), ["ru"]);
        assert_eq!(lang_tags_from_href("https://example.test/?tema=escuro&lang=pt-BR&lang=en"), ["pt-BR", "en"]);
        assert_eq!(lang_tags_from_href("https://example.test/?lang="), Vec::<String>::new());
        assert_eq!(lang_tags_from_href("https://example.test/?language=ru"), Vec::<String>::new());
        assert_eq!(lang_tags_from_href("https://example.test/"), Vec::<String>::new());
        assert_eq!(lang_tags_from_href(""), Vec::<String>::new());
    }

    #[test]
    fn a_fragment_is_not_a_query_and_not_part_of_a_tag() {
        assert_eq!(lang_tags_from_href("https://example.test/#secao?lang=ru"), Vec::<String>::new());
        assert_eq!(lang_tags_from_href("https://example.test/?lang=pt#secao"), ["pt"]);
    }

    #[test]
    fn malformed_pairs_are_skipped_without_losing_their_neighbours() {
        // No '=', empty pairs and a trailing '&' carry no tag; the real ones still arrive.
        assert_eq!(lang_tags_from_href("https://example.test/?lang&lang=ru&&tema&lang=pt&"), ["ru", "pt"]);
        // The key is exact and case-sensitive, and a second '?' is part of the value it lands in.
        assert_eq!(lang_tags_from_href("https://example.test/?Lang=ru& lang=pt"), Vec::<String>::new());
        assert_eq!(lang_tags_from_href("https://example.test/?tema=a?lang=ru"), Vec::<String>::new());
        assert_eq!(lang_tags_from_href("https://example.test/?lang=pt?x"), ["pt?x"]);
        // An '=' inside the value stays in the value; only the first one splits the pair.
        assert_eq!(lang_tags_from_href("https://example.test/?lang=pt=BR"), ["pt=BR"]);
        // A query with nothing in it, and a '?' with no query at all.
        assert_eq!(lang_tags_from_href("https://example.test/?"), Vec::<String>::new());
        assert_eq!(lang_tags_from_href("https://example.test/?#secao"), Vec::<String>::new());
    }

    #[test]
    fn percent_escapes_in_a_shared_link_are_decoded() {
        assert_eq!(lang_tags_from_href("https://example.test/?lang=pt%2DBR"), ["pt-BR"]);
        assert_eq!(lang_tags_from_href("https://example.test/?l%61ng=%72%75"), ["ru"]);
        // A '%' that names no byte stays literal, as does '+': neither is a language tag, and
        // both are left for the tag parser to reject rather than silently rewritten here.
        assert_eq!(lang_tags_from_href("https://example.test/?lang=pt%2"), ["pt%2"]);
        assert_eq!(lang_tags_from_href("https://example.test/?lang=pt%ZZ"), ["pt%ZZ"]);
        assert_eq!(lang_tags_from_href("https://example.test/?lang=pt+BR"), ["pt+BR"]);
        // Escapes that decode to non-UTF-8 bytes do not panic; the tag simply will not match.
        assert_eq!(lang_tags_from_href("https://example.test/?lang=%FF"), ["\u{fffd}"]);
    }

    #[test]
    fn desktop_user_agents_name_their_platform() {
        let cases = [
            ("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36", Platform { os: Os::Windows, arch: Arch::X64 }),
            ("Mozilla/5.0 (Macintosh; ARM64 Mac OS X 14_4) AppleWebKit/605.1.15", Platform { os: Os::MacOs, arch: Arch::Arm64 }),
            ("Mozilla/5.0 (X11; Linux aarch64; rv:128.0) Gecko/20100101 Firefox/128.0", Platform { os: Os::Linux, arch: Arch::Arm64 }),
            ("Mozilla/5.0 (X11; Linux i686; rv:128.0) Gecko/20100101 Firefox/128.0", Platform { os: Os::Linux, arch: Arch::X86 }),
            ("Mozilla/5.0 (X11; FreeBSD amd64; rv:128.0) Gecko/20100101 Firefox/128.0", Platform { os: Os::FreeBsd, arch: Arch::X64 }),
            ("Mozilla/5.0 (X11; Linux riscv64; rv:128.0) Gecko/20100101 Firefox/128.0", Platform { os: Os::Linux, arch: Arch::Riscv64 }),
            // Case does not matter, and a desktop that names no CPU reads as x64.
            ("MOZILLA/5.0 (WINDOWS NT 10.0) APPLEWEBKIT/537.36", Platform { os: Os::Windows, arch: Arch::X64 }),
            ("Mozilla/5.0 (Windows NT 10.0; ARM64) AppleWebKit/537.36", Platform { os: Os::Windows, arch: Arch::Arm64 }),
            ("Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15", Platform { os: Os::MacOs, arch: Arch::X64 }),
            ("Mozilla/5.0 (X11; Linux armv8l; rv:128.0) Gecko/20100101 Firefox/128.0", Platform { os: Os::Linux, arch: Arch::Arm64 }),
            // ARMv9 is 64-bit like ARMv8; only the 32-bit spellings below get no platform.
            ("Mozilla/5.0 (X11; Linux armv9l; rv:128.0) Gecko/20100101 Firefox/128.0", Platform { os: Os::Linux, arch: Arch::Arm64 }),
            ("Mozilla/5.0 (X11; Linux i386; rv:128.0) Gecko/20100101 Firefox/128.0", Platform { os: Os::Linux, arch: Arch::X86 }),
            ("Mozilla/5.0 (X11; FreeBSD arm64; rv:128.0) Gecko/20100101 Firefox/128.0", Platform { os: Os::FreeBsd, arch: Arch::Arm64 }),
            // 64-bit x86 under its other spellings; WOW64 is a 32-bit browser on 64-bit Windows.
            ("Mozilla/5.0 (X11; Linux x86_64; rv:128.0) Gecko/20100101 Firefox/128.0", Platform { os: Os::Linux, arch: Arch::X64 }),
            ("Mozilla/5.0 (Windows NT 10.0; WOW64) AppleWebKit/537.36", Platform { os: Os::Windows, arch: Arch::X64 }),
            // A bare "x86" and its older spellings name a 32-bit CPU, not the x64 default.
            ("Mozilla/5.0 (Windows NT 10.0; x86) AppleWebKit/537.36", Platform { os: Os::Windows, arch: Arch::X86 }),
            ("Mozilla/5.0 (X11; Linux i586; rv:128.0) Gecko/20100101 Firefox/128.0", Platform { os: Os::Linux, arch: Arch::X86 }),
            ("Mozilla/5.0 (X11; Linux ia32; rv:128.0) Gecko/20100101 Firefox/128.0", Platform { os: Os::Linux, arch: Arch::X86 }),
            // Win64/Win32 alone still name a Windows desktop, at the width they claim.
            ("Mozilla/5.0 (Win64; x64) AppleWebKit/537.36", Platform { os: Os::Windows, arch: Arch::X64 }),
            ("Mozilla/5.0 (Win32) AppleWebKit/537.36", Platform { os: Os::Windows, arch: Arch::X86 }),
            // "WinNT" alone names Windows too, at the width its CPU token claims.
            ("Mozilla/5.0 (WinNT; x86_64) AppleWebKit/537.36", Platform { os: Os::Windows, arch: Arch::X64 }),
            ("Mozilla/5.0 (WinNT; i686) AppleWebKit/537.36", Platform { os: Os::Windows, arch: Arch::X86 }),
            // Server 2016 and newer are NT 10-based, so spelled out by year
            // they keep the Windows download the pre-10 servers below lose.
            ("Mozilla/5.0 (Windows Server 2022; Win64; x64) AppleWebKit/537.36", Platform { os: Os::Windows, arch: Arch::X64 }),
            // Storage Server 2016 is NT 10-based too, so unlike its pre-10
            // years below it keeps the Windows download.
            ("Mozilla/5.0 (Windows Storage Server 2016; Win64; x64) AppleWebKit/537.36", Platform { os: Os::Windows, arch: Arch::X64 }),
            // IoT Enterprise is a full NT 10 desktop system, unlike the
            // IoT Core/Team/Holographic/S mode editions turned away below.
            ("Mozilla/5.0 (Windows 10 IoT Enterprise; Win64; x64) AppleWebKit/537.36", Platform { os: Os::Windows, arch: Arch::X64 }),
            // "x86-64" with a hyphen is the same 64-bit CPU, not the bare 32-bit "x86".
            ("Mozilla/5.0 (X11; Linux x86-64; rv:128.0) Gecko/20100101 Firefox/128.0", Platform { os: Os::Linux, arch: Arch::X64 }),
            ("Mozilla/5.0 (X11; FreeBSD x86-64; rv:128.0) Gecko/20100101 Firefox/128.0", Platform { os: Os::FreeBsd, arch: Arch::X64 }),
            // "i86pc" is the old PC-platform name for 32-bit x86; it contains no "x86"
            // for the bare spelling above to catch, so it used to read as the x64 default.
            ("Mozilla/5.0 (X11; Linux i86pc; rv:128.0) Gecko/20100101 Firefox/128.0", Platform { os: Os::Linux, arch: Arch::X86 }),
            ("Mozilla/5.0 (X11; Linux x86pc; rv:128.0) Gecko/20100101 Firefox/128.0", Platform { os: Os::Linux, arch: Arch::X86 }),
            // "MacOS" written as one word names the same desktop as "Mac OS"/"Macintosh";
            // the phones and watches that claim "like Mac OS X" are turned away above.
            ("Mozilla/5.0 (MacOS; ARM64) AppleWebKit/605.1.15", Platform { os: Os::MacOs, arch: Arch::Arm64 }),
            ("Mozilla/5.0 (MacOS 14_4; x86_64) AppleWebKit/605.1.15", Platform { os: Os::MacOs, arch: Arch::X64 }),
            // "OSX"/"OS X" without the word Mac name the same desktop; the phones, watches
            // and televisions that claim "like Mac OS X" are turned away above. The "OS X"
            // spellings keep their boundary so "CrOS x86_64" (ChromeOS, below) stays out.
            ("Mozilla/5.0 (OSX; ARM64) AppleWebKit/605.1.15", Platform { os: Os::MacOs, arch: Arch::Arm64 }),
            ("Mozilla/5.0 (OS X 10_15_7; x86_64) AppleWebKit/605.1.15", Platform { os: Os::MacOs, arch: Arch::X64 }),
            ("Mozilla/5.0 (OS X; ARM64) AppleWebKit/605.1.15", Platform { os: Os::MacOs, arch: Arch::Arm64 }),
        ];
        for (ua, platform) in cases {
            assert_eq!(platform_from_user_agent(ua), Some(platform), "{ua}");
        }
    }

    #[test]
    fn phones_tablets_and_unknown_systems_get_no_platform() {
        for ua in [
            "Mozilla/5.0 (iPhone; CPU iPhone OS 17_4 like Mac OS X) AppleWebKit/605.1.15",
            "Mozilla/5.0 (iPad; CPU OS 17_4 like Mac OS X) AppleWebKit/605.1.15",
            "Mozilla/5.0 (Linux; Android 14; Pixel 8) AppleWebKit/537.36",
            "Mozilla/5.0 (Windows Phone 10.0; Android 4.2.1; Lumia 950) AppleWebKit/537.36",
            // Windows CE / Mobile name "Windows" but run no desktop download, even on x86.
            "Mozilla/4.0 (compatible; MSIE 6.0; Windows CE 6.0; x86)",
            "Mozilla/5.0 (Windows Mobile 10.0; ARM64) AppleWebKit/537.36",
            // Windows 95/98/ME name "Windows" but run no current download either;
            // spelled out they used to fall through to the Windows x64 default.
            "Mozilla/4.0 (compatible; MSIE 5.0; Windows 95)",
            "Mozilla/4.0 (compatible; MSIE 6.0; Windows 98; Win 9x 4.90)",
            "Mozilla/4.0 (compatible; MSIE 6.0; Windows ME)",
            "Mozilla/4.0 (compatible; MSIE 6.0; Win98)",
            // The still older Windows releases name "Windows" too and run no
            // current download either; spelled out they used to fall through
            // to the Windows x64 default.
            "Mozilla/4.0 (compatible; MSIE 5.0; Windows NT 4.0)",
            "Mozilla/3.0 (compatible; MSIE 3.0; Windows NT 3.51)",
            "Mozilla/4.0 (compatible; MSIE 5.0; Windows 3.1)",
            "Mozilla/3.0 (Win16; I)",
            // Windows NT 5.x (2000/XP/Server 2003) names "Windows" but runs
            // no current download either, spelled out or by NT version.
            "Mozilla/4.0 (compatible; MSIE 6.0; Windows NT 5.1)",
            "Mozilla/4.0 (compatible; MSIE 5.0; Windows 2000)",
            "Mozilla/4.0 (compatible; MSIE 6.0; Windows XP)",
            "Mozilla/4.0 (compatible; MSIE 6.0; WinXP)",
            // Windows NT 6.x (Vista/7/8/8.1) names "Windows" but runs no
            // current download either, spelled out or by NT version.
            "Mozilla/5.0 (Windows NT 6.1; Win64; x64) AppleWebKit/537.36",
            "Mozilla/4.0 (compatible; MSIE 7.0; Windows Vista)",
            "Mozilla/5.0 (Windows 7; Win64; x64) AppleWebKit/537.36",
            "Mozilla/5.0 (Windows 8.1; Win64; x64) AppleWebKit/537.36",
            // The same pre-10 NT releases spelled "WinNT" without the word
            // Windows name the desktop the check below accepts, but run no
            // current download either.
            "Mozilla/5.0 (WinNT 6.1; Win64; x64) AppleWebKit/537.36",
            "Mozilla/4.0 (compatible; MSIE 6.0; WinNT 5.1)",
            "Mozilla/4.0 (compatible; MSIE 5.0; WinNT 4.0)",
            "Mozilla/3.0 (compatible; MSIE 3.0; WinNT 3.51)",
            // The pre-10 server releases spelled out by year name "Windows"
            // too, but run no current download either; the R2 spellings
            // contain the year token above them.
            "Mozilla/5.0 (Windows Server 2012 R2; Win64; x64) AppleWebKit/537.36",
            "Mozilla/5.0 (Windows Server 2012; Win64; x64) AppleWebKit/537.36",
            "Mozilla/5.0 (Windows Server 2008 R2; Win64; x64) AppleWebKit/537.36",
            "Mozilla/4.0 (compatible; MSIE 6.0; Windows Server 2003)",
            // The pre-10 server editions with a word between "Windows" and
            // "Server" miss the year tokens above, but name "Windows" and
            // run no current download either.
            "Mozilla/5.0 (Windows Home Server 2011; Win64; x64) AppleWebKit/537.36",
            "Mozilla/5.0 (Windows Small Business Server 2011; Win64; x64) AppleWebKit/537.36",
            "Mozilla/5.0 (Windows Essential Business Server 2008; Win64; x64) AppleWebKit/537.36",
            "Mozilla/5.0 (Windows MultiPoint Server 2012; Win64; x64) AppleWebKit/537.36",
            "Mozilla/5.0 (Windows Storage Server 2012; Win64; x64) AppleWebKit/537.36",
            "Mozilla/5.0 (Windows Storage Server 2008; Win64; x64) AppleWebKit/537.36",
            "Mozilla/4.0 (compatible; MSIE 6.0; Windows Storage Server 2003)",
            "Mozilla/5.0 (Windows HPC Server 2008 R2; Win64; x64) AppleWebKit/537.36",
            "Mozilla/5.0 (Windows Web Server 2008; Win64; x64) AppleWebKit/537.36",
            "Mozilla/4.0 (compatible; MSIE 6.0; Windows Compute Cluster Server 2003)",
            "Mozilla/4.0 (compatible; MSIE 6.0; Windows Unified Data Storage Server 2003)",
            // The pre-10 client/embedded editions spelled out by name
            // miss the tokens above, but name "Windows" and run no
            // current download either.
            "Mozilla/4.0 (compatible; MSIE 6.0; Windows Fundamentals for Legacy PCs)",
            "Mozilla/5.0 (Windows Thin PC; Win64; x64) AppleWebKit/537.36",
            "Mozilla/4.0 (compatible; MSIE 8.0; Windows Embedded POSReady 2009)",
            "Mozilla/5.0 (Windows Embedded Standard 7; Win64; x64) AppleWebKit/537.36",
            "Mozilla/5.0 (Windows Embedded Enterprise; Win64; x64) AppleWebKit/537.36",
            "Mozilla/5.0 (Windows Embedded Compact 2013; ARM) AppleWebKit/537.36",
            "Mozilla/5.0 (Windows Embedded Handheld 6.5; ARM) AppleWebKit/537.36",
            "Mozilla/5.0 (Windows Embedded Automotive 7; ARM) AppleWebKit/537.36",
            "Mozilla/4.0 (compatible; MSIE 6.0; Windows Embedded NavReady 2009)",
            "Mozilla/5.0 (Windows Embedded 8.1 Industry; Win64; x64) AppleWebKit/537.36",
            "Mozilla/4.0 (compatible; MSIE 6.0; Windows Embedded CE 6.0)",
            "Mozilla/4.0 (compatible; MSIE 5.0; Windows NT Embedded 4.0; Win64; x64)",
            "Mozilla/4.0 (compatible; MSIE 6.0; Windows Embedded for Point of Service; Win64; x64)",
            "Mozilla/5.0 (Windows Embedded Industry; Win64; x64) AppleWebKit/537.36",
            "Mozilla/4.0 (compatible; MSIE 6.0; Windows XP Embedded; Win64; x64)",
            // Classic Windows spelled by edition name still names
            // "Windows", but runs no current download either.
            "Mozilla/4.0 (compatible; MSIE 6.0; Windows Millennium Edition)",
            "Mozilla/3.0 (compatible; MSIE 3.0; Windows for Workgroups 3.11)",
            "Mozilla/4.0 (compatible; MSIE 5.0; Windows NT Workstation 4.0; Win64; x64)",
            "Mozilla/4.0 (compatible; MSIE 5.0; Windows NT Server 4.0; Win64; x64)",
            "Mozilla/4.0 (compatible; MSIE 5.0; Windows NT Terminal Server 4.0; Win64; x64)",
            "Mozilla/3.0 (compatible; MSIE 3.0; Windows 3.0)",
            "Mozilla/3.0 (compatible; MSIE 3.0; Windows 2.0)",
            "Mozilla/3.0 (compatible; MSIE 3.0; Windows 1.0)",
            "Mozilla/3.0 (compatible; MSIE 3.0; Windows 3.11)",
            // Windows RT and Windows 10 Mobile name "Windows" too, but run no
            // desktop download either; spelled out they used to fall through
            // to the Windows x64 default (or Windows ARM64 on the phone).
            "Mozilla/5.0 (compatible; MSIE 10.0; Windows RT; Trident/6.0)",
            "Mozilla/5.0 (Windows RT 8.1) AppleWebKit/537.36",
            "Mozilla/5.0 (Windows 10 Mobile; ARM64) AppleWebKit/537.36",
            "Mozilla/5.0 (Win10 Mobile; ARM64) AppleWebKit/537.36",
            // NT 10-based editions without a desktop still name "Windows",
            // but run no desktop download: IoT Core, Team (Surface Hub),
            // Holographic (headsets) and S mode (Store apps only).
            "Mozilla/5.0 (Windows 10 IoT Core; ARM64) AppleWebKit/537.36",
            "Mozilla/5.0 (Windows IoT Core; Win64; x64) AppleWebKit/537.36",
            "Mozilla/5.0 (Windows 10 Team; Win64; x64) AppleWebKit/537.36",
            "Mozilla/5.0 (Windows Holographic; Win64; x64) AppleWebKit/537.36",
            "Mozilla/5.0 (Windows 10 S; Win64; x64) AppleWebKit/537.36",
            "Mozilla/5.0 (Windows 10 S) AppleWebKit/537.36",
            "Mozilla/5.0 (Windows 10 S mode; Win64; x64) AppleWebKit/537.36",
            "Mozilla/5.0 (Windows 11 S mode; Win64; x64) AppleWebKit/537.36",
            // The bare S without "mode", and the Home/Pro S spellings,
            // are the same Store-only editions.
            "Mozilla/5.0 (Windows 11 S; Win64; x64) AppleWebKit/537.36",
            "Mozilla/5.0 (Windows 11 S) AppleWebKit/537.36",
            "Mozilla/5.0 (Windows 10 S Education; Win64; x64) AppleWebKit/537.36",
            "Mozilla/5.0 (Windows 10 Home S; Win64; x64) AppleWebKit/537.36",
            "Mozilla/5.0 (Windows 10 Home S) AppleWebKit/537.36",
            "Mozilla/5.0 (Windows 11 Home S mode; Win64; x64) AppleWebKit/537.36",
            "Mozilla/5.0 (Windows 11 Home S; Win64; x64) AppleWebKit/537.36",
            "Mozilla/5.0 (Windows 10 Pro S; Win64; x64) AppleWebKit/537.36",
            "Mozilla/5.0 (Windows 10 Pro S) AppleWebKit/537.36",
            "Mozilla/5.0 (Windows 11 Pro S Education; Win64; x64) AppleWebKit/537.36",
            "Mozilla/5.0 (Windows 11 Pro S; Win64; x64) AppleWebKit/537.36",
            "Mozilla/5.0 (Windows 11 Home S) AppleWebKit/537.36",
            "Mozilla/5.0 (Windows 10 Home S mode; Win64; x64) AppleWebKit/537.36",
            "Mozilla/5.0 (Windows 10 Pro S mode; Win64; x64) AppleWebKit/537.36",
            "Mozilla/5.0 (Windows 11 Pro S) AppleWebKit/537.36",
            // Windows 11 SE only runs approved apps, and Server Core and
            // Nano Server have no desktop shell, so none of them takes
            // the desktop download either.
            "Mozilla/5.0 (Windows 11 SE; Win64; x64) AppleWebKit/537.36",
            "Mozilla/5.0 (Windows 11 SE) AppleWebKit/537.36",
            "Mozilla/5.0 (Windows 11 SE Education; Win64; x64) AppleWebKit/537.36",
            "Mozilla/5.0 (Windows Server Core 2022; Win64; x64) AppleWebKit/537.36",
            "Mozilla/5.0 (Windows Nano Server; Win64; x64) AppleWebKit/537.36",
            // Windows PE, the Recovery Environment and Core OS name
            // "Windows" but are setup/repair/shell-less systems, not
            // desktops that take the download.
            "Mozilla/5.0 (Windows PE; Win64; x64) AppleWebKit/537.36",
            "Mozilla/5.0 (Windows PE) AppleWebKit/537.36",
            "Mozilla/5.0 (Windows PE 10.0; Win64; x64) AppleWebKit/537.36",
            "Mozilla/5.0 (Windows Preinstallation Environment; Win64; x64) AppleWebKit/537.36",
            "Mozilla/5.0 (Windows Recovery Environment; Win64; x64) AppleWebKit/537.36",
            "Mozilla/5.0 (Windows Core OS; Win64; x64) AppleWebKit/537.36",
            "Mozilla/5.0 (Nano Server; Win64; x64) AppleWebKit/537.36",
            // Mixed Reality headsets, the bare Team edition and the
            // Surface Hub board itself name "Windows" but take no
            // desktop download either.
            "Mozilla/5.0 (Windows Mixed Reality; Win64; x64) AppleWebKit/537.36",
            "Mozilla/5.0 (Windows Team; Win64; x64) AppleWebKit/537.36",
            "Mozilla/5.0 (Windows Team) AppleWebKit/537.36",
            "Mozilla/5.0 (Windows Team Edition; Win64; x64) AppleWebKit/537.36",
            "Mozilla/5.0 (Windows NT 10.0; Surface Hub; Win64; x64) AppleWebKit/537.36",
            // S mode spelled the official way, with "in" before the
            // mode, and the cancelled Windows 10X take no desktop
            // download either.
            "Mozilla/5.0 (Windows 10 in S mode; Win64; x64) AppleWebKit/537.36",
            "Mozilla/5.0 (Windows 11 Home in S mode; Win64; x64) AppleWebKit/537.36",
            "Mozilla/5.0 (Windows 10X; Win64; x64) AppleWebKit/537.36",
            // Classic Mac OS names "Mac OS" but predates Mac OS X and runs no
            // current download; spelled out it used to fall through to the
            // Mac x64 default, as did a 68K Macintosh naming no Mac OS at all.
            "Mozilla/5.0 (Macintosh; U; Mac OS 9.2; en-US)",
            "Mozilla/4.0 (compatible; MSIE 5.0; Mac OS 8.6)",
            "Mozilla/3.0 (Macintosh; I; Mac OS 7.6)",
            "Mozilla/3.0 (Macintosh; I; Mac OS 6.0.8)",
            "Mozilla/3.0 (Macintosh; I; Mac OS 5.0)",
            "Mozilla/3.0 (Macintosh; I; Mac OS 4.0)",
            "Mozilla/3.0 (Macintosh; I; Mac OS 3.0)",
            "Mozilla/3.0 (Macintosh; I; Mac OS 2.0)",
            "Mozilla/3.0 (Macintosh; I; Mac OS 1.0)",
            "Mozilla/3.0 (Macintosh; I; 68K)",
            // The same classic releases spelled "MacOS" without the space
            // are still classic Mac OS, not the Mac x64 default.
            "Mozilla/5.0 (Macintosh; U; MacOS 9.2; en-US)",
            "Mozilla/4.0 (compatible; MSIE 5.0; MacOS 8.6)",
            "Mozilla/3.0 (Macintosh; I; MacOS 7.6)",
            "Mozilla/3.0 (Macintosh; I; MacOS 6.0.8)",
            "Mozilla/3.0 (Macintosh; I; MacOS 5.0)",
            "Mozilla/3.0 (Macintosh; I; MacOS 4.0)",
            "Mozilla/3.0 (Macintosh; I; MacOS 3.0)",
            "Mozilla/3.0 (Macintosh; I; MacOS 2.0)",
            "Mozilla/3.0 (Macintosh; I; MacOS 1.0)",
            // Mac OS X 10.4/10.5 predates every current download too; with an
            // Intel CPU or none at all it used to read as the Mac x64 default.
            "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_5_8) AppleWebKit/534.50",
            "Mozilla/5.0 (Macintosh; U; Intel Mac OS X 10_4_11; en) AppleWebKit/523.12",
            "Mozilla/5.0 (Macintosh; U; Mac OS X 10.5; en-US) AppleWebKit/523.12",
            "Mozilla/5.0 (Macintosh; U; Mac OS X 10.4; en-US) AppleWebKit/523.12",
            // Mac OS X 10.2/10.3 is older still; naming no PowerPC CPU it
            // used to read as the Mac x64 default the same way.
            "Mozilla/5.0 (Macintosh; U; Mac OS X 10_3_9; en) AppleWebKit/312.8",
            "Mozilla/5.0 (Macintosh; U; Mac OS X 10_2_8; en) AppleWebKit/125.5",
            "Mozilla/5.0 (Macintosh; U; Mac OS X 10.3; en-US) AppleWebKit/312.8",
            "Mozilla/5.0 (Macintosh; U; Mac OS X 10.2; en-US) AppleWebKit/125.5",
            // Mac OS X 10.0/10.1 is the oldest of all; naming no PowerPC
            // CPU it used to read as the Mac x64 default the same way.
            "Mozilla/5.0 (Macintosh; U; Mac OS X 10_1_5; en) AppleWebKit/85.8",
            "Mozilla/5.0 (Macintosh; U; Mac OS X 10_0_4; en) AppleWebKit/85.8",
            "Mozilla/5.0 (Macintosh; U; Mac OS X 10.1; en-US) AppleWebKit/85.8",
            "Mozilla/5.0 (Macintosh; U; Mac OS X 10.0; en-US) AppleWebKit/85.8",
            // Mac OS X 10.6/10.7 likewise predates every current
            // download; with an Intel CPU or none named it used to read
            // as the Mac x64 default.
            "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_7_5) AppleWebKit/534.57",
            "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_6_8) AppleWebKit/534.50",
            "Mozilla/5.0 (Macintosh; U; Mac OS X 10.7; en-US) AppleWebKit/534.57",
            "Mozilla/5.0 (Macintosh; U; Mac OS X 10.6; en-US) AppleWebKit/534.50",
            // Mac OS X 10.8/10.9 likewise predates every current
            // download; with an Intel CPU or none named it used to read
            // as the Mac x64 default.
            "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_9_5) AppleWebKit/537.78",
            "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_8_5) AppleWebKit/536.30",
            "Mozilla/5.0 (Macintosh; U; Mac OS X 10.9; en-US) AppleWebKit/537.78",
            "Mozilla/5.0 (Macintosh; U; Mac OS X 10.8; en-US) AppleWebKit/536.30",
            // Mac OS X 10.10/10.11 likewise predates the macOS 11.0
            // minimum; with an Intel CPU or none named it used to read
            // as the Mac x64 default.
            "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_11_6) AppleWebKit/601.7.7",
            "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_10_5) AppleWebKit/600.8.9",
            "Mozilla/5.0 (Macintosh; U; Mac OS X 10.11; en-US) AppleWebKit/601.7.7",
            "Mozilla/5.0 (Macintosh; U; Mac OS X 10.10; en-US) AppleWebKit/600.8.9",
            // Mac OS X 10.12/10.13 likewise predates the macOS 11.0
            // minimum; with an Intel CPU or none named it used to read
            // as the Mac x64 default.
            "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_13_6) AppleWebKit/605.1.15",
            "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_12_6) AppleWebKit/603.3.8",
            "Mozilla/5.0 (Macintosh; U; Mac OS X 10.13; en-US) AppleWebKit/605.1.15",
            "Mozilla/5.0 (Macintosh; U; Mac OS X 10.12; en-US) AppleWebKit/603.3.8",
            // macOS 10.14 likewise predates the macOS 11.0 minimum; with
            // an Intel CPU or none named it used to read as the Mac x64
            // default. (10.15 stays supported: it is the frozen agent
            // string modern browsers send on macOS 11 and newer.)
            "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_14_6) AppleWebKit/605.1.15",
            "Mozilla/5.0 (Macintosh; U; Mac OS X 10.14; en-US) AppleWebKit/605.1.15",
            // 10.12/10.13 in the shorter spellings the desktop check
            // accepts is still below the macOS 11.0 minimum, not the
            // Mac x64 default.
            "Mozilla/5.0 (Macintosh; Intel MacOS 10_13_6) AppleWebKit/605.1.15",
            "Mozilla/5.0 (Macintosh; Intel MacOS 10_12_6) AppleWebKit/603.3.8",
            "Mozilla/5.0 (Macintosh; U; MacOS 10.13; en-US) AppleWebKit/605.1.15",
            "Mozilla/5.0 (Macintosh; U; MacOS 10.12; en-US) AppleWebKit/603.3.8",
            "Mozilla/5.0 (OSX 10_13_6; x86_64) AppleWebKit/605.1.15",
            "Mozilla/5.0 (OSX 10_12_6; x86_64) AppleWebKit/603.3.8",
            "Mozilla/5.0 (OSX 10.13; x86_64) AppleWebKit/605.1.15",
            "Mozilla/5.0 (OSX 10.12; x86_64) AppleWebKit/603.3.8",
            "Mozilla/5.0 (OS X 10_13_6; x86_64) AppleWebKit/605.1.15",
            "Mozilla/5.0 (OS X 10_12_6; x86_64) AppleWebKit/603.3.8",
            "Mozilla/5.0 (OS X 10.13; x86_64) AppleWebKit/605.1.15",
            "Mozilla/5.0 (OS X 10.12; x86_64) AppleWebKit/603.3.8",
            // 10.14 in the shorter spellings the desktop check accepts is
            // still below the macOS 11.0 minimum, not the Mac x64 default.
            "Mozilla/5.0 (Macintosh; Intel MacOS 10_14_6) AppleWebKit/605.1.15",
            "Mozilla/5.0 (Macintosh; U; MacOS 10.14; en-US) AppleWebKit/605.1.15",
            "Mozilla/5.0 (OSX 10_14_6; x86_64) AppleWebKit/605.1.15",
            "Mozilla/5.0 (OSX 10.14; x86_64) AppleWebKit/605.1.15",
            "Mozilla/5.0 (OS X 10_14_6; x86_64) AppleWebKit/605.1.15",
            "Mozilla/5.0 (OS X 10.14; x86_64) AppleWebKit/605.1.15",
            // 10.10/10.11 in the shorter spellings the desktop check
            // accepts is still below the macOS 11.0 minimum, not the
            // Mac x64 default.
            "Mozilla/5.0 (Macintosh; Intel MacOS 10_11_6) AppleWebKit/601.7.7",
            "Mozilla/5.0 (Macintosh; Intel MacOS 10_10_5) AppleWebKit/600.8.9",
            "Mozilla/5.0 (Macintosh; U; MacOS 10.11; en-US) AppleWebKit/601.7.7",
            "Mozilla/5.0 (Macintosh; U; MacOS 10.10; en-US) AppleWebKit/600.8.9",
            "Mozilla/5.0 (OSX 10_11_6; x86_64) AppleWebKit/601.7.7",
            "Mozilla/5.0 (OSX 10_10_5; x86_64) AppleWebKit/600.8.9",
            "Mozilla/5.0 (OSX 10.11; x86_64) AppleWebKit/601.7.7",
            "Mozilla/5.0 (OSX 10.10; x86_64) AppleWebKit/600.8.9",
            "Mozilla/5.0 (OS X 10_11_6; x86_64) AppleWebKit/601.7.7",
            "Mozilla/5.0 (OS X 10_10_5; x86_64) AppleWebKit/600.8.9",
            "Mozilla/5.0 (OS X 10.11; x86_64) AppleWebKit/601.7.7",
            "Mozilla/5.0 (OS X 10.10; x86_64) AppleWebKit/600.8.9",
            // 10.8/10.9 in the shorter spellings the desktop check accepts
            // likewise predates every current download, not the Mac x64
            // default.
            "Mozilla/5.0 (Macintosh; Intel MacOS 10_9_5) AppleWebKit/537.78",
            "Mozilla/5.0 (Macintosh; Intel MacOS 10_8_5) AppleWebKit/536.30",
            "Mozilla/5.0 (Macintosh; U; MacOS 10.9; en-US) AppleWebKit/537.78",
            "Mozilla/5.0 (Macintosh; U; MacOS 10.8; en-US) AppleWebKit/536.30",
            "Mozilla/5.0 (OSX 10_9_5; x86_64) AppleWebKit/537.78",
            "Mozilla/5.0 (OSX 10_8_5; x86_64) AppleWebKit/536.30",
            "Mozilla/5.0 (OSX 10.9; x86_64) AppleWebKit/537.78",
            "Mozilla/5.0 (OSX 10.8; x86_64) AppleWebKit/536.30",
            "Mozilla/5.0 (OS X 10_9_5; x86_64) AppleWebKit/537.78",
            "Mozilla/5.0 (OS X 10_8_5; x86_64) AppleWebKit/536.30",
            "Mozilla/5.0 (OS X 10.9; x86_64) AppleWebKit/537.78",
            "Mozilla/5.0 (OS X 10.8; x86_64) AppleWebKit/536.30",
            // 10.4/10.5 in the shorter spellings the desktop check accepts
            // likewise predates every current download, not the Mac x64
            // default.
            "Mozilla/5.0 (Macintosh; Intel MacOS 10_5_8) AppleWebKit/534.50",
            "Mozilla/5.0 (Macintosh; U; Intel MacOS 10_4_11; en) AppleWebKit/523.12",
            "Mozilla/5.0 (Macintosh; U; MacOS 10.5; en-US) AppleWebKit/523.12",
            "Mozilla/5.0 (Macintosh; U; MacOS 10.4; en-US) AppleWebKit/523.12",
            "Mozilla/5.0 (OSX 10_5_8; x86_64) AppleWebKit/534.50",
            "Mozilla/5.0 (OSX 10_4_11; x86_64) AppleWebKit/523.12",
            "Mozilla/5.0 (OSX 10.5; x86_64) AppleWebKit/523.12",
            "Mozilla/5.0 (OSX 10.4; x86_64) AppleWebKit/523.12",
            "Mozilla/5.0 (OS X 10_5_8; x86_64) AppleWebKit/534.50",
            "Mozilla/5.0 (OS X 10_4_11; x86_64) AppleWebKit/523.12",
            "Mozilla/5.0 (OS X 10.5; x86_64) AppleWebKit/523.12",
            "Mozilla/5.0 (OS X 10.4; x86_64) AppleWebKit/523.12",
            // 10.6/10.7 in the shorter spellings the desktop check accepts
            // likewise predates every current download, not the Mac x64
            // default.
            "Mozilla/5.0 (Macintosh; Intel MacOS 10_7_5) AppleWebKit/534.57",
            "Mozilla/5.0 (Macintosh; Intel MacOS 10_6_8) AppleWebKit/534.50",
            "Mozilla/5.0 (Macintosh; U; MacOS 10.7; en-US) AppleWebKit/534.57",
            "Mozilla/5.0 (Macintosh; U; MacOS 10.6; en-US) AppleWebKit/534.50",
            "Mozilla/5.0 (OSX 10_7_5; x86_64) AppleWebKit/534.57",
            "Mozilla/5.0 (OSX 10_6_8; x86_64) AppleWebKit/534.50",
            "Mozilla/5.0 (OSX 10.7; x86_64) AppleWebKit/534.57",
            "Mozilla/5.0 (OSX 10.6; x86_64) AppleWebKit/534.50",
            "Mozilla/5.0 (OS X 10_7_5; x86_64) AppleWebKit/534.57",
            "Mozilla/5.0 (OS X 10_6_8; x86_64) AppleWebKit/534.50",
            "Mozilla/5.0 (OS X 10.7; x86_64) AppleWebKit/534.57",
            "Mozilla/5.0 (OS X 10.6; x86_64) AppleWebKit/534.50",
            // 10.2/10.3 in the shorter spellings the desktop check accepts
            // likewise predates every current download, not the Mac x64
            // default.
            "Mozilla/5.0 (Macintosh; U; MacOS 10_3_9; en) AppleWebKit/312.8",
            "Mozilla/5.0 (Macintosh; U; MacOS 10_2_8; en) AppleWebKit/125.5",
            "Mozilla/5.0 (Macintosh; U; MacOS 10.3; en-US) AppleWebKit/312.8",
            "Mozilla/5.0 (Macintosh; U; MacOS 10.2; en-US) AppleWebKit/125.5",
            "Mozilla/5.0 (OSX 10_3_9; x86_64) AppleWebKit/312.8",
            "Mozilla/5.0 (OSX 10_2_8; x86_64) AppleWebKit/125.5",
            "Mozilla/5.0 (OSX 10.3; x86_64) AppleWebKit/312.8",
            "Mozilla/5.0 (OSX 10.2; x86_64) AppleWebKit/125.5",
            "Mozilla/5.0 (OS X 10_3_9; x86_64) AppleWebKit/312.8",
            "Mozilla/5.0 (OS X 10_2_8; x86_64) AppleWebKit/125.5",
            "Mozilla/5.0 (OS X 10.3; x86_64) AppleWebKit/312.8",
            "Mozilla/5.0 (OS X 10.2; x86_64) AppleWebKit/125.5",
            // 10.0/10.1 in the shorter spellings the desktop check accepts
            // likewise predates every current download, not the Mac x64
            // default.
            "Mozilla/5.0 (Macintosh; U; MacOS 10_1_5; en) AppleWebKit/85.8",
            "Mozilla/5.0 (Macintosh; U; MacOS 10_0_4; en) AppleWebKit/85.8",
            "Mozilla/5.0 (Macintosh; U; MacOS 10.1; en-US) AppleWebKit/85.8",
            "Mozilla/5.0 (Macintosh; U; MacOS 10.0; en-US) AppleWebKit/85.8",
            "Mozilla/5.0 (OSX 10_1_5; x86_64) AppleWebKit/85.8",
            "Mozilla/5.0 (OSX 10_0_4; x86_64) AppleWebKit/85.8",
            "Mozilla/5.0 (OSX 10.1; x86_64) AppleWebKit/85.8",
            "Mozilla/5.0 (OSX 10.0; x86_64) AppleWebKit/85.8",
            "Mozilla/5.0 (OS X 10_1_5; x86_64) AppleWebKit/85.8",
            "Mozilla/5.0 (OS X 10_0_4; x86_64) AppleWebKit/85.8",
            "Mozilla/5.0 (OS X 10.1; x86_64) AppleWebKit/85.8",
            "Mozilla/5.0 (OS X 10.0; x86_64) AppleWebKit/85.8",
            // Phone, tablet and TV systems naming a desktop OS they cannot run downloads for.
            "Mozilla/5.0 (Linux; Tizen 2.4; SM-Z130H) AppleWebKit/537.36",
            "Mozilla/5.0 (SMART-TV; Linux; Tizen 6.5) AppleWebKit/537.36",
            "Mozilla/5.0 (Linux; webOS 1.4.5; U; en-US) AppleWebKit/532.2",
            "Mozilla/5.0 (BB10; Touch) AppleWebKit/537.10+ (KHTML, like Gecko) Version/10.0.9.2372 Mobile Safari/537.10+",
            "Mozilla/5.0 (BlackBerry; U; BlackBerry 9900; en) AppleWebKit/534.11+",
            "Mozilla/5.0 (Mobile; LYF/F90M/LYF-F90M-000-14-132-060817; rv:48.0) Gecko/48.0 Firefox/48.0 KAIOS/2.5",
            "Mozilla/5.0 (SymbianOS/9.4; Series60/5.0 Nokia5800d-1; Profile/MIDP-2.1) AppleWebKit/525",
            "Opera/9.80 (Windows Mobile; Opera Mini/5.1.21594/27.1407; U; en) Presto/2.8.119 Version/11.10",
            // An Xbox names Windows NT/Win64 and a TV browser names Linux; neither runs a
            // desktop download, so neither gets a platform.
            "Mozilla/5.0 (Windows NT 10.0; Win64; x64; Xbox; Xbox One) AppleWebKit/537.36",
            "Mozilla/5.0 (Windows NT 10.0; Win64; x64; Xbox; Xbox Series X) AppleWebKit/537.36",
            "HbbTV/1.6.1 ( ; ; Linux; ) AppleWebKit/537.36",
            "Mozilla/5.0 (SMART-TV; Linux; en-US) AppleWebKit/537.36",
            // An Apple TV names Mac OS X and e-readers/older TVs name Linux, none with a CPU:
            // the x64 desktop default would offer a download none of them can run.
            "Mozilla/5.0 (AppleTV; U; CPU OS 8_4_1 like Mac OS X; en-us) AppleWebKit/600.1.4",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/528.5+ (KHTML, like Gecko) Version/4.0 Kindle/3.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/533.4+ (KHTML, like Gecko) Kobo Touch",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) VIERA/1.0",
            "Mozilla/5.0 (compatible; NetCast; U) AppleWebKit/537.36 (KHTML, like Gecko) Linux",
            // A Tesla and a Quest headset name Linux x86_64 and CE-HTML/NetTV televisions
            // name Linux or Windows; none of them runs a desktop download either.
            "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36 Tesla/2024.2.3",
            "Mozilla/5.0 (X11; Linux x86_64; Quest 3) AppleWebKit/537.36 (KHTML, like Gecko) OculusBrowser/32.0.0.0 Safari/537.36",
            "Opera/9.80 (Linux; U; CE-HTML/1.0 NETTV/3.0.1; en) Presto/2.12.362 Version/12.11",
            "Mozilla/5.0 (Windows NT 6.0; U; CE-HTML/1.0; en) AppleWebKit/534.20 (KHTML, like Gecko) NetTV/2.0.0",
            // Sharp Aquos, Hisense VIDAA and Sony Bravia TVs and the PocketBook reader
            // claim Linux with no desktop CPU; none of them runs a desktop download.
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) AquosBrowser/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/537.36 (KHTML, like Gecko) VIDAA/1.0 Hisense",
            "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) BRAVIA 4K",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/533.4+ (KHTML, like Gecko) PocketBook/1.0",
            // Silk's desktop view claims Linux x86_64 and the first Kindle Fire claimed a
            // Macintosh; a Cast receiver and a WPE set-top box claim Linux x86_64. None of
            // them runs a desktop download.
            "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Silk/44.1.54 like Chrome/44.0.2403.63 Safari/537.36",
            "Mozilla/5.0 (Macintosh; U; Intel Mac OS X 10_6_3; en-us; Silk/1.0.13.81_10003810) AppleWebKit/533.16 (KHTML, like Gecko) Version/5.0 Safari/533.16",
            "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/68.0.3440.87 Safari/537.36 CrKey/1.34.149937",
            "Mozilla/5.0 (Linux; x86_64 GNU/Linux) AppleWebKit/601.1 (KHTML, like Gecko) Version/8.0 Safari/601.1 WPE",
            // Embedded TV runtimes name Linux x86_64 as well: Cobalt/Starboard, the
            // Firebolt app platform and TiVo OS run on TVs and set-top boxes, so none
            // of them gets the desktop download their user agent seems to ask for.
            "Mozilla/5.0 (X11; Linux x86_64) Cobalt/23.lts.1.0-qa (unlike Gecko) v8/8.8.278.8-jit gles Starboard/15",
            "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36 Starboard/15",
            "Mozilla/5.0 (Linux; x86_64 GNU/Linux) AppleWebKit/601.1 (KHTML, like Gecko) Version/8.0 Safari/601.1 ComcastAppPlatform AX061AEI Firebolt/0.8.1",
            "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36 TiVoOS/19.1021.16-ng",
            // Vizio SmartCast and Philips TVs, a Roku player and a Chromecast receiver
            // name Linux x86_64 as well; none of them runs a desktop download.
            "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36 SmartCast/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) PhilipsTV/1.0",
            "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36 Roku/1.0",
            "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36 Chromecast/1.0",
            // The zero spelling of webOS, HarmonyOS and Sailfish phones and the
            // NetFront embedded browser name Linux (often x86_64) as well; none of
            // them runs a desktop download.
            "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36 Web0S/1.0",
            "Mozilla/5.0 (Linux; HarmonyOS 4.0; ALN-AL00) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36",
            "Mozilla/5.0 (Linux; U; Jolla; Sailfish; Mobile; rv:78.0) Gecko/78.0 Firefox/78.0 SailfishBrowser/1.0",
            "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) NetFront/4.1 Safari/537.36",
            // An Apple Watch names Mac OS X and Fuchsia, postmarketOS and the Espial
            // television browser name Linux; none of them runs a desktop download.
            "Mozilla/5.0 (Apple Watch; CPU watchOS 10_4 like Mac OS X) AppleWebKit/605.1.15",
            "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36 Fuchsia/1.0",
            "Mozilla/5.0 (Linux; postmarketOS; aarch64; rv:128.0) Gecko/128.0 Firefox/128.0",
            "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Espial/1.0 Safari/537.36",
            // Nook and Tolino e-readers and the ANT Galio television browser name
            // Linux with no desktop CPU, and LuneOS phones name Linux aarch64;
            // none of them runs a desktop download.
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/533.4+ (KHTML, like Gecko) NOOK/1.0",
            "Mozilla/5.0 (Linux; U; de-DE) AppleWebKit/534.26 (KHTML, like Gecko) Tolino/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) ANTGalio/3.1",
            "Mozilla/5.0 (Linux; LuneOS; aarch64; rv:128.0) Gecko/128.0 Firefox/128.0",
            // E-ink tablets and WhaleOS televisions name Linux as well; none of
            // them runs a desktop download.
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) BOOX/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) reMarkable/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Supernote/1.0",
            "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36 WhaleOS/1.0",
            // Smart-television platforms name Linux as well; none of them
            // runs a desktop download.
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Vewd/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Foxxum/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) NetRange/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Orsay/1.0",
            // Television browsers and smart-TV platforms name Linux as well;
            // none of them runs a desktop download.
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Ekioh/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Oregan/1.0",
            "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36 Zeasn/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Vestel/1.0",
            // Satellite receivers name Linux as well; none of them runs a
            // desktop download.
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Enigma2/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Dreambox/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Vuplus/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) OpenPLi/1.0",
            // Televisions name Linux as well; none of them runs a
            // desktop download.
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Grundig/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Loewe/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) REGZA/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) BeoVision/1.0",
            // More televisions name Linux as well; none of them runs a
            // desktop download.
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Metz/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Blaupunkt/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Telefunken/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Hitachi/1.0",
            // More televisions name Linux as well; none of them runs a
            // desktop download.
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Sanyo/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Emerson/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Funai/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Magnavox/1.0",
            // More televisions name Linux as well; none of them runs a
            // desktop download.
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) JVC/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Skyworth/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Changhong/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Konka/1.0",
            // More televisions name Linux as well; none of them runs a
            // desktop download.
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Thomson/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Insignia/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Seiki/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Westinghouse/1.0",
            // More televisions name Linux as well; none of them runs a
            // desktop download.
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Haier/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Polaroid/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Sceptre/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Proscan/1.0",
            // More televisions name Linux as well; none of them runs a
            // desktop download.
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Dynex/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Apex/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Coby/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Curtis/1.0",
            // More televisions name Linux as well; none of them runs a
            // desktop download.
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Element/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Furrion/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Sansui/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Supersonic/1.0",
            // More televisions name Linux as well; none of them runs a
            // desktop download.
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Naxa/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Pyle/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Craig/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) SunBrite/1.0",
            // More televisions name Linux as well; none of them runs a
            // desktop download.
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Hisense/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Vizio/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Panasonic/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Toshiba/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Samsung/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) TCL/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Xiaomi/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Philips/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Sony/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Sharp/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Pioneer/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Zenith/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Akai/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Daewoo/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Mitsubishi/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Onida/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) LeEco/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Coocaa/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) FFalcon/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Koryo/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Finlux/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Digihome/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Videocon/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Micromax/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Salora/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Nordmende/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Reflexion/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) TechniSat/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Cello/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Luxor/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Logik/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Medion/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Bush/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Alba/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Goodmans/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Ferguson/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Tevion/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Dyon/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Xoro/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Kendo/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Kogan/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Bauhn/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Vivax/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Englaon/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Linsar/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Veon/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Kivi/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Bravis/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Andersson/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Sencor/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Gogen/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Erisson/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Beko/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Arcelik/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Orion/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) UMC/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Celcus/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Sandstrom/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Matsui/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Technika/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Sylvania/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Jensen/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Axxera/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Connexx/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Profilo/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Regal/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Schaub/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Graetz/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Axen/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Onvo/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Sunny/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Dijitsu/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Nevir/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Engel/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) TDSystems/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Airis/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Woxter/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Prixton/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Vieta/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Grunkel/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Philco/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Semp/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) AOC/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Britania/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Gradiente/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) CCE/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Positivo/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Multilaser/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Aiwa/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Elgin/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Mondial/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Amvox/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Lenoxx/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Foston/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Intelbras/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Aquario/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Visiontec/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Greatek/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Tomate/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Lehmox/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Hyundai/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Maxwell/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Starlight/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Allview/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Supra/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Rolsen/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Hanseatic/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Hartens/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Brandt/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Oceanic/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Tokai/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Akura/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Akira/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Ergo/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Harper/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Prestigio/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Mystery/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Digma/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Gazer/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) DEXP/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Vitek/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Shivaki/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Horizont/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Vityaz/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Rubin/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Novex/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Irbis/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Asano/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) BBK/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Soundmax/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Fusion/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Cameron/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Elenberg/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Trony/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Condor/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Mastertech/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) ChiQ/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Kodak/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Realme/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) OnePlus/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Motorola/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Nokia/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Honor/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Infinix/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Tecno/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Itel/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Vivo/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Oppo/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) ZTE/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Gionee/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Lava/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Intex/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Karbonn/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Xolo/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Spice/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Coolpad/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Celkon/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) iBall/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Swipe/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Meizu/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Nubia/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Blackview/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Ulefone/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Doogee/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Oukitel/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Cubot/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Umidigi/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Elephone/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Vernee/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Smartisan/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Wiko/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Archos/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) ZUK/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Qiku/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Homtom/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Unihertz/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Leagoo/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Bluboo/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Uhans/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Kingzone/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Maze/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Kyocera/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Sonim/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Crosscall/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) RugGear/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Nomu/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Hotwav/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Fossibot/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) AGM/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) iiiF150/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Oscal/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) BlackShark/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) RedMagic/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) iQOO/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Fairphone/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Huawei/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Xperia/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Poco/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Redmi/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Galaxy/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Pixel/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Zenfone/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Razr/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Yota/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Camon/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Pova/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Phantom/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) ThinkPhone/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Spark/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Reno/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Narzo/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Civi/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Nord/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Nova/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Moto/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Lumia/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Arrows/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Digno/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Basio/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Torque/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Rakuten/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Alcatel/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Fujitsu/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Casio/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) HTC/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Essential/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Vertu/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Palm/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Wileyfox/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Kazam/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Yezz/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Logicom/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Symphony/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Walton/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Techwood/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Schneider/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) myPhone/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Hammer/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) MaxCom/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Evolveo/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Nioh/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Kruger/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Manta/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Overmax/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Vonino/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) GoClever/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Modecom/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Nabi/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) DragonTouch/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Azpen/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Contixo/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Vankyo/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Fusion5/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Ematic/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) iView/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Nextbook/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) NuVision/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) LeapFrog/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Kurio/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Lexibook/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Digiland/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) ViewSonic/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) TrekStor/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Denver/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Ramos/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Onda/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Ainol/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Alldocube/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) PiPO/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Ployer/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Colorfly/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Vido/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Chuwi/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Teclast/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Jumper/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Voyo/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Headwolf/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Xgody/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Yestel/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Doro/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Emporia/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Gigaset/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Brondi/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Switel/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Bea-fon/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Audioline/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Telme/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Mudita/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Punkt/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Shiftphone/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Teracube/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Volla/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) UBports/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Mobian/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Lomiri/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Phosh/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Purism/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Librem/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) PinePhone/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Pine64/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Droidian/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) NemoMobile/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) PlasmaMobile/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) AsteroidOS/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Replicant/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Halium/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) OpenMoko/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) LineageOS/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) GrapheneOS/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) CalyxOS/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) iodéOS/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) DivestOS/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) ArrowOS/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) crDroid/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) PixelExperience/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) OmniROM/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Havoc-OS/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) BlissROMs/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) DerpFest/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) SuperiorOS/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) EvolutionX/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) ProjectElixir/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) AwakenOS/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) CorvusOS/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) NusantaraROM/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) AncientOS/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) CherishOS/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) SparkOS/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) VoltageOS/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) RisingOS/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) PixelOS/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) AlphaDroid/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) DotOS/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) RevengeOS/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) AOSiP/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) ResurrectionRemix/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) AICP/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) DirtyUnicorns/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) CarbonROM/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Bootleggers/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Nameless/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) AOSPA/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) SlimROMs/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) MoKee/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) SyberiaOS/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) OctaviOS/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) LegionOS/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) ShapeShiftOS/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) StagOS/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) PotatoOS/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) KangOS/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) RiceDroid/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) CipherOS/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) FluidOS/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) BananaDroid/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Matrixx/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) HyperOS/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) MIUI/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) OneUI/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) ColorOS/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) OxygenOS/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) FuntouchOS/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) MagicOS/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) RealmeUI/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) NothingOS/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) ZenUI/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) EMUI/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Flyme/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) OriginOS/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) HiOS/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) ZUI/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) SmartisanOS/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) NubiaUI/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) AmigoOS/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) YunOS/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) LewaOS/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) FireOS/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) HydrogenOS/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) MyOS/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) JoyUI/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) XOS/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) MagicUI/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) CyanogenOS/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) MonsterUI/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Murena/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) BlissPop/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) PixysOS/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) XDroid/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) ExTHMUI/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) ParanoidAndroid/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) ValidusOS/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) TipsyOS/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Beanstalk/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) TeslaOS/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) LiquidSmooth/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Vanir/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) AOKP/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) PureNexus/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) XenonHD/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) HalogenOS/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) PixelPlusUI/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) InfinityX/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) AfterlifeOS/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) NusantaraProject/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) LMODroid/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) YAAP/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) SailfishOS/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) UbuntuTouch/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) AxionOS/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) FuriOS/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) CloverProject/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) EternityOS/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) iodeOS/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) CopperheadOS/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) HavocOS/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) MistOS/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) ProtonAOSP/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) StatiXOS/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) AOSPExtended/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) DroidOnTime/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) ElixirOS/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) ZenXOS/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) PalladiumOS/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) GenesisOS/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) PACROM/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) LiquidRemix/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) RebootOS/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) PixelExperience/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) ColtOS/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) FireHound/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) ViperOS/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) GroundZero/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Havoc/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Corvus/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Octavi/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Nusantara/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) TequilaOS/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Sakura/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) MikuUI/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Descendant/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) WaveOS/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) NitrogenOS/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) DroidX/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) CrownOS/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) ExtendedUI/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) HorizonDroid/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) PixelBlaster/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Project404/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) GZOSP/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) CandyROMs/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) BrokenOS/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) HexagonROM/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) BlazeOS/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) RiceDroid/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) BlissOS/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) UnicornOS/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) ZenithOS/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) PixelDust/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) ChromaROM/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) BrokenROM/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) CyanogenMod/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) NamelessROM/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) MahdiROM/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) ExodusROM/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) SlimKat/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Temasek/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) GummyROM/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) PurityROM/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) TouchWiz/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) GraceUX/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) MyUI/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) ROG UI/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) MotoBlur/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) HTC Sense/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Optimus UI/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Timescape/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) LG UX/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Dell Stage/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Acer UI/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Vibe UI/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) MiFavor/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Cool UI/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Amigo UI/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Nubia UI/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Xperia UI/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Emotion UI/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) itelOS/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Baidu OS/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) LeWa OS/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Funtouch/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) One UI/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Magic UI/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Yun OS/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Hydrogen OS/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) AliOS/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) TencentOS/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) 360 OS/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) BlueOS/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Ubuntu Touch/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Plasma Mobile/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Wear OS/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) tvOS/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Fire OS/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) visionOS/1.0",
            "Mozilla/5.0 (Watch; CPU watchOS 10_4 like Mac OS X) AppleWebKit/605.1.15",
            "Mozilla/5.0 (Speaker; CPU audioOS 17_0 like Mac OS X) AppleWebKit/605.1.15",
            "Mozilla/5.0 (Bridge; CPU bridgeOS 8_0 like Mac OS X) AppleWebKit/605.1.15",
            "Mozilla/5.0 (HomePod; CPU OS 17_0 like Mac OS X) AppleWebKit/605.1.15",
            "Mozilla/5.0 (CarPlay; CPU OS 17_0 like Mac OS X) AppleWebKit/605.1.15",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Echo Show/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Google TV/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Meta Portal/1.0",
            "Mozilla/5.0 (Windows NT 10.0; Win64; x64; HoloLens) AppleWebKit/537.36",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Magic Leap/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Nest Hub/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Fire TV/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Fitbit/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Garmin/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Amazfit/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) TicWatch/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Withings/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Polar/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Suunto/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) COROS/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Wahoo/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Whoop/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Oura/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Hammerhead/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Peloton/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Tonal/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Hydrow/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) NordicTrack/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Echelon/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) iFit/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) ProForm/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Bowflex/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Schwinn/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Nautilus/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Precor/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Technogym/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) LifeFitness/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) StarTrac/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Cybex/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) HammerStrength/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) OctaneFitness/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) SportsArt/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) TrueFitness/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Woodway/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) MatrixFitness/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) SpiritFitness/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Landice/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) BodySolid/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) HorizonFitness/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) SoleFitness/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) VisionFitness/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) FreeMotion/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Keiser/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) StairMaster/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Concept2/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) AssaultFitness/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) WaterRower/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Ergatta/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Aviron/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) TempoFit/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Speediance/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Vitruvian/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) CLMBR/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) CAROLBike/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Kabata/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) OxeFit/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Voltra/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Ancore/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Tonal/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) iFIT/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Eleiko/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) RogueFitness/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Wattbike/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) StagesCycling/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) RepFitness/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) TitanFitness/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) VulcanStrength/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) FringeSport/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) BellsOfSteel/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Sorinex/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Xterra/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) SunnyHealth/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Marcy/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) GoldsGym/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) BodyCraft/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) InspireFitness/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Powertec/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) ValorFitness/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) HoistFitness/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) TuffStuff/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) YorkBarbell/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) CAPBarbell/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Ironmaster/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Weider/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Hampton/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Ivanko/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Pendlay/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) AgainFaster/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) PRxPerformance/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) GetRXd/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Werksan/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Uesaka/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Zhangkong/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Leoko/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) BullFitness/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) AmericanBarbell/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) TexasStrengthSystems/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) WatsonFitness/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Gym80/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Panatta/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) AtlantisStrength/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) ArsenalStrength/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) PrimeFitness/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) EscapeFitness/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Merrithew/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) BalancedBody/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) StottPilates/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) PeakPilates/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) GratzPilates/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) AlignPilates/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) FletcherPilates/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) RomanasPilates/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) PowerPilates/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) PilatesCenter/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) LagreeFitness/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Solidcore/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) ClubPilates/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) PureBarre/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Orangetheory/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) F45Training/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) SoulCycle/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) CycleBar/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Barrys/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) TitleBoxing/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) BurnBootCamp/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) CrunchFitness/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) PlanetFitness/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) AnytimeFitness/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Equinox/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) LAFitness/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) 24HourFitness/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) LifeTimeFitness/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) BlinkFitness/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) EOSFitness/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) SnapFitness/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) RetroFitness/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) UFCGym/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) WorkoutAnytime/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) PureGym/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Gymbox/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) VirginActive/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) DavidLloyd/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) NuffieldHealth/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Bannatyne/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) FitnessFirst/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) TheGymGroup/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) WorldGym/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) PowerhouseGym/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) IronGym/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Metroflex/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) ChuzeFitness/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) VasaFitness/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) TruFit/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) FitnessConnection/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) GoodLifeFitness/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Fit4Less/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) FitnessWorld/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) ClubFitness/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) SmartFit/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) BlueFit/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Selfit/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Bodytech/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) BioRitmo/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Panobianco/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) JustFit/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) UltraAcademia/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) SkyFit/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) PratiqueFitness/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) EngenhariaDoCorpo/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Gavioes/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) RedFit/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) CiaAthletica/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) AcademiaFormula/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) RunnerAcademia/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) TotalPass/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Wellhub/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Ironberg/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Mormaii/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) VelocityAcademia/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) LiveAcademia/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) MovaFit/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) NewFitAcademia/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) FitOne/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) EvoqueAcademia/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) CompanhiaAthletica/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) Pro3Academia/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) XPrimeAcademia/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) AllFitAcademia/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) FitClassAcademia/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) YesFitAcademia/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) IronFitAcademia/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) GymFitAcademia/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) FitLifeAcademia/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) SportFitAcademia/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) PowerFitAcademia/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) TopFitAcademia/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) MaxFitAcademia/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) StrongFitAcademia/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) UltraFitAcademia/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) PrimeFitAcademia/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) MasterFitAcademia/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) EliteFitAcademia/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) RoyalFitAcademia/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) GrandFitAcademia/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) MegaFitAcademia/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) SuperFitAcademia/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) EnergyFitAcademia/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) VitalFitAcademia/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) ActiveFitAcademia/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) HealthyFitAcademia/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) AlphaFitAcademia/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) BetaFitAcademia/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) OmegaFitAcademia/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) CoreFitAcademia/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) DeltaFitAcademia/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) GammaFitAcademia/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) SigmaFitAcademia/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) ZenFitAcademia/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) NovaFitAcademia/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) PulseFitAcademia/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) FlexFitAcademia/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) PeakFitAcademia/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) WaveFitAcademia/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) StormFitAcademia/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) ForceFitAcademia/1.0",
            "Mozilla/5.0 (Linux; U; en-US) AppleWebKit/534.26 (KHTML, like Gecko) SpeedFitAcademia/1.0",
            "Mozilla/5.0 (X11; CrOS x86_64 14541.0.0) AppleWebKit/537.36",
            "Mozilla/5.0 (X11; OpenBSD amd64; rv:128.0) Gecko/20100101 Firefox/128.0",
            "",
        ] {
            assert_eq!(platform_from_user_agent(ua), None, "{ua}");
        }
    }

    #[test]
    fn a_named_cpu_without_a_download_gets_no_platform_not_x64() {
        for ua in [
            "Mozilla/5.0 (X11; Linux armv7l; rv:128.0) Gecko/20100101 Firefox/128.0",
            "Mozilla/5.0 (X11; Linux armv6l; rv:128.0) Gecko/20100101 Firefox/128.0",
            "Mozilla/5.0 (Windows NT 6.3; ARM) AppleWebKit/537.36",
            "Mozilla/5.0 (X11; Linux ppc64le; rv:128.0) Gecko/20100101 Firefox/128.0",
            "Mozilla/5.0 (X11; Linux s390x; rv:128.0) Gecko/20100101 Firefox/128.0",
            "Mozilla/5.0 (X11; Linux mips64; rv:128.0) Gecko/20100101 Firefox/128.0",
            "Mozilla/5.0 (X11; Linux riscv32; rv:128.0) Gecko/20100101 Firefox/128.0",
            "Mozilla/5.0 (X11; Linux loongarch64; rv:128.0) Gecko/20100101 Firefox/128.0",
            // The short LoongArch spelling names the same CPU with no download, not x64.
            "Mozilla/5.0 (X11; Linux loong64; rv:128.0) Gecko/20100101 Firefox/128.0",
            // Older and niche CPUs name themselves the same way and have no download either:
            // DEC Alpha, PA-RISC (hppa), Motorola 68k, SuperH (sh4) and Elbrus (e2k) must
            // not fall through to the x64 default a CPU-less desktop gets.
            "Mozilla/5.0 (X11; Linux alpha; rv:128.0) Gecko/20100101 Firefox/128.0",
            "Mozilla/5.0 (X11; Linux hppa64; rv:128.0) Gecko/20100101 Firefox/128.0",
            // "parisc" is PA-RISC under its kernel name; it contains no "hppa" for the
            // spelling above to catch, so it used to read as the x64 default.
            "Mozilla/5.0 (X11; Linux parisc64; rv:128.0) Gecko/20100101 Firefox/128.0",
            "Mozilla/5.0 (X11; Linux m68k; rv:128.0) Gecko/20100101 Firefox/128.0",
            "Mozilla/5.0 (X11; Linux sh4; rv:128.0) Gecko/20100101 Firefox/128.0",
            "Mozilla/5.0 (X11; Linux e2k; rv:128.0) Gecko/20100101 Firefox/128.0",
            // A phone naming a desktop system and a 32-bit CPU is still a phone.
            "Mozilla/5.0 (iPod touch; CPU iPhone OS 15_0 like Mac OS X) AppleWebKit/605.1.15",
        ] {
            assert_eq!(platform_from_user_agent(ua), None, "{ua}");
        }
    }

    #[test]
    fn no_platform_tokens_have_no_duplicates_or_redundant_entries() {
        // Matching is substring on the lowercased agent: an uppercase token could never
        // match, a duplicate does nothing, and a token containing another token is already
        // covered by the shorter one. All three only grow the list, so none may creep back.
        for (i, token) in NO_PLATFORM_TOKENS.iter().enumerate() {
            assert!(!token.is_empty(), "empty token at {i}");
            assert_eq!(*token, token.to_lowercase(), "{token} is not lowercase");
            for (j, other) in NO_PLATFORM_TOKENS.iter().enumerate() {
                if i != j {
                    assert!(!token.contains(other), "{token} is redundant: it contains {other}");
                }
            }
        }
    }
}
