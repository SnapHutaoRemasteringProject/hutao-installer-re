#!/usr/bin/env python3
"""校验前端 `invoke()` 调用与后端 `generate_handler!` 注册的命令集合是否一致。

用法:
    python tools/verify_contract.py            # 在仓库根目录运行

输出:
    * 前端调用但后端未注册的命令（缺失）
    * 后端注册但前端未调用的命令（多出，允许存在）
    * 参数名不一致（camelCase -> snake_case 映射后比较）
"""
import os
import re
import sys

# 英文 Windows（如 GitHub Actions 的 cp1252 控制台）无法编码中文输出，
# 会以 UnicodeEncodeError 让脚本失败；统一改成 UTF-8 输出。
if hasattr(sys.stdout, "reconfigure"):
    sys.stdout.reconfigure(encoding="utf-8", errors="replace")

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
SRC = os.path.join(ROOT, "src")
TAURI_SRC = os.path.join(ROOT, "src-tauri", "src", "main.rs")

INVOKE_RE = re.compile(r"invoke(?:<[^;()]*?>)?\(\s*'([a-z0-9_]+)'\s*(?:,\s*(\{[^}]*\}))?", re.S)
HANDLER_RE = re.compile(r"generate_handler!\[(.*?)\]", re.S)


def frontend_commands():
    found = {}
    for dirpath, _, files in os.walk(SRC):
        for name in files:
            if not name.endswith((".ts", ".vue")):
                continue
            path = os.path.join(dirpath, name)
            text = open(path, encoding="utf-8").read()
            for match in INVOKE_RE.finditer(text):
                cmd = match.group(1)
                args = match.group(2) or ""
                keys = re.findall(r"(\w+)\s*[:,}]", args)
                found.setdefault(cmd, set()).update(k for k in keys if k not in ("", "id"))
    return found


def backend_commands():
    text = open(TAURI_SRC, encoding="utf-8").read()
    m = HANDLER_RE.search(text)
    if not m:
        return set()
    return {x.strip() for x in m.group(1).split(",") if x.strip()}


def backend_args():
    """从 main.rs 的命令函数签名里取参数（去掉 app/常量参数）。"""
    text = open(TAURI_SRC, encoding="utf-8").read()
    result = {}
    for m in re.finditer(r"#\[tauri::command\]\s*(?:pub\s+)?async\s+fn\s+(\w+)\s*\(([^)]*)\)", text, re.S):
        name, params = m.group(1), m.group(2)
        args = []
        for part in params.split(","):
            part = part.strip()
            if not part or ":" not in part:
                continue
            arg = part.split(":")[0].strip()
            if arg in ("app", "window"):
                continue
            args.append(arg)
        result[name] = set(args)
    return result


def camel_to_snake(name):
    return re.sub(r"(?<!^)(?=[A-Z])", "_", name).lower()


def main():
    front = frontend_commands()
    back = backend_commands()
    back_args = backend_args()

    print("frontend commands :", len(front))
    print("backend commands  :", len(back))

    missing = sorted(set(front) - back)
    extra = sorted(back - set(front))
    print("\n[缺失] 前端调用但后端未注册:", missing or "无")
    print("[多出] 后端注册但前端未调用:", extra or "无")

    print("\n[参数] 前端 -> 后端:")
    problems = 0
    for cmd in sorted(front):
        if cmd not in back_args:
            continue
        front_keys = {camel_to_snake(k) for k in front[cmd]}
        back_keys = back_args[cmd]
        unknown = front_keys - back_keys
        if unknown:
            problems += 1
            print(f"  {cmd}: 前端多出 {sorted(unknown)}，后端 {sorted(back_keys)}")
    if not problems:
        print("  全部一致")

    ok = not missing and not problems
    print("\n结果:", "PASS" if ok else "FAIL")
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())

