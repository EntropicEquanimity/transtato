"""Brief local Qwen 4 and write the single file it returns.

usage: python -I qwen.py BRIEF.md OUT_PATH [CONTEXT_FILE ...]
Context files are included verbatim (keep the total under ~10k tokens; 16k context).
Prints a one-line summary; exits 1 if no code block came back.
"""
import json, re, sys, time, urllib.request, pathlib

URL = "http://127.0.0.1:8080/v1/chat/completions"
SYSTEM = ("You are a senior software engineer. Follow the brief exactly. "
          "Reply with ONLY the complete contents of the one requested file, in a single fenced code block. "
          "No explanations before or after.")

def main():
    brief = pathlib.Path(sys.argv[1]).read_text(encoding="utf-8")
    out = pathlib.Path(sys.argv[2])
    ctx = []
    for p in sys.argv[3:]:
        ctx.append(f"--- {p} ---\n" + pathlib.Path(p).read_text(encoding="utf-8"))
    user = brief + ("\n\n# Context files\n" + "\n\n".join(ctx) if ctx else "") + f"\n\nWrite the file: {out.as_posix()}"
    body = json.dumps({"model": "qwen4-35b-a3b", "temperature": 0.2, "max_tokens": 9000, "chat_template_kwargs": {"enable_thinking": False},
                       "messages": [{"role": "system", "content": SYSTEM}, {"role": "user", "content": user}]}).encode()
    t = time.time()
    req = urllib.request.Request(URL, body, {"Content-Type": "application/json"})
    with urllib.request.urlopen(req, timeout=1800) as r:
        data = json.load(r)
    text = data["choices"][0]["message"]["content"]
    text = re.sub(r"<think>.*?</think>", "", text, flags=re.S)
    blocks = re.findall(r"```[^\n]*\n(.*?)```", text, flags=re.S)
    if not blocks:
        print(f"NO CODE BLOCK ({len(text)} chars). Head: {text[:300]!r}")
        sys.exit(1)
    code = max(blocks, key=len)
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(code, encoding="utf-8", newline="\n")
    u = data.get("usage", {})
    print(f"wrote {out} ({code.count(chr(10))+1} lines) in {time.time()-t:.0f}s, tokens in/out {u.get('prompt_tokens')}/{u.get('completion_tokens')}, {(u.get('completion_tokens') or 0)/max(1,time.time()-t):.1f} tok/s")

if __name__ == "__main__":
    main()
