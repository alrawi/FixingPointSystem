#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-only
"""Take the pictures of the Install Guide (docs/wiki/images/install).

Needs Python with playwright and Pillow, and a Chrome or Chromium. Run it on a
computer with a fresh `fps up` and one finished `fps demo`, never on an install
with real tests, because the pictures are public:

    guide_pictures.py --chrome PATH --token-file FILE --text DIR --report FILE --out DIR
    guide_pictures.py --chrome PATH --download --out DIR

FILE of --token-file holds the output of `fps token`, --report is the report.html
of the demo, and DIR of --text holds the output of each command as <name>.txt, see
TERMINALS. A terminal picture is that text drawn in a terminal window. The token is
never drawn.
"""

import argparse
import html
import os
import pathlib
import re

from PIL import Image
from playwright.sync_api import sync_playwright

URL = "http://127.0.0.1:8443/"
WIDTH = 1240
HOME = "~"
BUNDLE = "~/Downloads/fixingpoint"

# picture: (directory, [(command, text file, words to mark)], lines to keep at the head and the tail)
TERMINALS = {
    "terminal-check": (
        HOME,
        [("uname -sr; uname -m", "uname", ["6.18", "x86_64"])],
        None,
    ),
    "terminal-unpack": (
        "~/Downloads",
        [
            ("tar -xzf fixingpoint-linux-x86_64.tar.gz", None, []),
            ("cd fixingpoint", None, []),
            ("ls", "unpack", []),
        ],
        None,
    ),
    "terminal-up": (BUNDLE, [("./fps up", "up", ["http://127.0.0.1:8443/"])], None),
    "terminal-demo": (
        BUNDLE,
        [("./fps demo", "demo", ["Verdict:  passed", "report.html"])],
        None,
    ),
    "terminal-token": (BUNDLE, [("./fps token", "token", [])], None),
    "terminal-setup": (
        BUNDLE,
        [
            (
                'sudo ./fps setup --operator "$USER"',
                "setup",
                ["is installed and running"],
            )
        ],
        (5, 15),
    ),
    "terminal-status": (HOME, [("fps status", "after", ["running", "online"])], None),
    "terminal-uninstall": (
        HOME,
        [
            (
                "sudo /usr/local/bin/fps uninstall --purge",
                "uninstall",
                ["is removed, with its data"],
            )
        ],
        (4, 7),
    ),
}

STYLE = """body{margin:0;padding:14px;background:#fff;width:1040px}
.w{border-radius:9px;overflow:hidden;background:#1d2330;box-shadow:0 1px 5px #0006}
.t{background:#363d4d;color:#cfd5e1;font:14px/34px sans-serif;text-align:center}
pre{margin:0;padding:14px 18px 18px;color:#e4e8f0;font:16px/1.45 'DejaVu Sans Mono',monospace;white-space:pre-wrap;overflow-wrap:anywhere}
.p{color:#7bd88f}.c{color:#fff;font-weight:700}.g{color:#8f98ab}
mark{background:none;color:#ffd866;font-weight:700}"""

MARK = """(e, [n, corner]) => {
  const r = e.getBoundingClientRect(), d = document.createElement('div'), b = document.createElement('div');
  d.className = 'guide-mark';
  d.style.cssText = `position:absolute;z-index:9999;pointer-events:none;box-sizing:border-box;border:3px solid #d4380d;border-radius:7px;left:${r.left + scrollX - 5}px;top:${r.top + scrollY - 4}px;width:${r.width + 10}px;height:${r.height + 8}px`;
  b.textContent = n;
  b.style.cssText = `position:absolute;right:${corner ? -16 : e.closest('nav') ? 4 : -37}px;top:${corner ? '-4px' : '50%'};margin-top:-14px;width:28px;height:28px;border-radius:50%;background:#d4380d;color:#fff;font:700 16px/28px sans-serif;text-align:center`;
  d.appendChild(b); document.body.appendChild(d); }"""


def terminal_html(where, steps, keep, texts):
    """Return the page of one terminal picture."""
    out = []
    for command, name, marks in steps:
        out.append(
            f'<span class="p">{html.escape(where)}$</span> <span class="c">{html.escape(command)}</span>'
        )
        if command.startswith("cd "):
            where = f"{where}/{command[3:]}"
        if name is None:
            continue
        lines = (texts / f"{name}.txt").read_text().rstrip("\n").split("\n")
        if keep and len(lines) > sum(keep):
            head, tail = keep
            left_out = len(lines) - head - tail
            lines = [*lines[:head], f"\0  ({left_out} more lines)", *lines[-tail:]]
        for line in lines:
            line = re.sub(
                r"\b[0-9a-f]{64}\b", "(64 letters and digits: your token)", line
            )
            text = html.escape(line)
            if line.startswith("\0"):
                text = f'<span class="g">{html.escape(line[1:])}</span>'
            for word in marks:
                text = text.replace(
                    html.escape(word), f"<mark>{html.escape(word)}</mark>"
                )
            out.append(text)
    return f"<style>{STYLE}</style><div class=w><div class=t>Terminal</div><pre>{chr(10).join(out)}</pre></div>"


class Pictures:
    def __init__(self, page, out):
        self.page, self.out = page, out

    def save(self, name, height=None, top=0):
        path = self.out / f"{name}.png"
        clip = {"x": 0, "y": top, "width": WIDTH, "height": height} if height else None
        self.page.screenshot(
            path=path, full_page=True, **({"clip": clip} if clip else {})
        )
        self.page.evaluate(
            "document.querySelectorAll('.guide-mark').forEach(e => e.remove())"
        )
        # 128 colors keep the text sharp and make the file about a third as large.
        Image.open(path).convert("RGB").quantize(128, dither=Image.Dither.NONE).save(
            path, optimize=True
        )
        print(path.name, path.stat().st_size)

    def mark(self, *items, corner=False):
        for number, item in enumerate(items, 1):
            item.first.evaluate(MARK, [number, corner])


def web(p, token):
    """Follow the guide in the web UI: sign in, make a test, run it, read the report."""
    page = p.page

    def link(name):
        return page.get_by_role("link", name=name, exact=True)

    def button(name):
        return page.get_by_role("button", name=name)

    field = page.locator("input[name=token]")
    page.goto(URL)
    field.wait_for()
    field.fill(token)
    p.mark(field, button("Sign in"))
    p.save("web-sign-in", 380)
    button("Sign in").click()
    page.locator("tr", has_text="online").first.wait_for()
    p.mark(page.locator("tr", has_text="online"))
    p.save("web-home", 480)
    link("Configurations").click()
    link("New configuration").wait_for()
    page.wait_for_timeout(500)
    p.mark(link("Configurations"), link("New configuration"))
    p.save("web-configurations", 360)
    link("New configuration").click()
    name = page.get_by_label("Name", exact=True).first
    name.wait_for()
    page.wait_for_timeout(1500)
    name.fill("my_first_test")
    p.mark(name, button("Save as new"), corner=True)
    p.save("web-new-configuration", 690)
    button("Save as new").click()
    link("Run this configuration").wait_for()
    p.mark(link("Run this configuration"))
    p.save("web-saved", 460)
    link("Run this configuration").click()
    agent = page.get_by_role("checkbox", name=re.compile("local"))
    agent.first.wait_for()
    agent.first.check()
    p.mark(
        page.locator("select"),
        page.locator("label", has_text="local (online)"),
        button("Start run"),
    )
    p.save("web-start-run", 420)
    button("Start run").click()
    page.get_by_text("Live. One sample arrives every second.").wait_for()
    page.wait_for_timeout(8000)
    p.mark(page.get_by_text("running", exact=True))
    p.save("web-live", 945)
    page.get_by_text("The run ended and the metrics are complete.").wait_for(
        timeout=60000
    )
    link("Report").click()
    page.get_by_text("Passed", exact=True).first.wait_for()
    p.mark(page.get_by_text("Passed", exact=True))
    p.save("web-report", 810)
    button("Sign out").click()
    field.fill("wrong")
    button("Sign in").click()
    page.get_by_role("alert").wait_for()
    p.save("web-wrong-token", 420)


def download(p):
    """Take the file list of the newest release on GitHub, with the file to choose."""
    page = p.page
    page.goto("https://github.com/alrawi/FixingPointSystem/releases/latest")
    # GitHub loads the list when it comes into view.
    page.evaluate("scrollTo(0, document.body.scrollHeight)")
    name = page.get_by_role("link", name="fixingpoint-linux-x86_64.tar.gz")
    name.first.wait_for(timeout=60000)
    page.evaluate("scrollTo(0, 0)")
    page.wait_for_timeout(1000)
    p.mark(name)
    p.save("download", 400, name.first.bounding_box()["y"] - 215)


def main():
    parser = argparse.ArgumentParser(
        description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter
    )
    parser.add_argument("--chrome", required=True)
    for name in ("token-file", "text", "report", "out"):
        parser.add_argument(f"--{name}", type=pathlib.Path)
    parser.add_argument(
        "--download",
        action="store_true",
        help="take only the download page, which needs the internet",
    )
    args = parser.parse_args()
    if (
        args.out is None
        or not args.download
        and None in (args.token_file, args.text, args.report)
    ):
        parser.error(
            "--out is needed, and --token-file, --text, and --report without --download"
        )
    args.out.mkdir(parents=True, exist_ok=True)
    with sync_playwright() as play:
        if args.download:
            proxy = os.environ.get("HTTPS_PROXY")
            browser = play.chromium.launch(
                executable_path=args.chrome,
                args=["--no-sandbox"],
                proxy={"server": proxy} if proxy else None,
            )
            download(
                Pictures(
                    browser.new_page(viewport={"width": WIDTH, "height": 900}), args.out
                )
            )
            browser.close()
            return
        token = re.search(r"\b[0-9a-f]{64}\b", args.token_file.read_text()).group()
        browser = play.chromium.launch(
            executable_path=args.chrome, args=["--no-sandbox", "--no-proxy-server"]
        )
        page = browser.new_page(viewport={"width": WIDTH, "height": 760})
        web(Pictures(page, args.out), token)
        page.goto(args.report.resolve().as_uri())
        Pictures(page, args.out).save("report-file", 700)
        page = browser.new_page(viewport={"width": 1068, "height": 80})
        for name, (where, steps, keep) in TERMINALS.items():
            page.set_content(terminal_html(where, steps, keep, args.text))
            Pictures(page, args.out).save(name)
        browser.close()


if __name__ == "__main__":
    main()
