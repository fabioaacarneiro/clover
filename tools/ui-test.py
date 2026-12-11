#!/usr/bin/env python3
"""Testes de interface do clover, sem tela (regra 17 do CONTEXT).

Sobe o clover com `--headless` (desenho na GPU, fora da tela), com XDG_RUNTIME_DIR e
configuração próprios, roda cada cenário de `tests/ui/*.scn` e confere os pixels das
capturas. Nada aparece na tela de quem usa o computador.

Uso: tools/ui-test.py [filtro]      (ex.: tools/ui-test.py float)
     CLOVER_UI_KEEP=1 mantém as capturas em target/ui-test/<cenário>/

Linhas do cenário:
  sleep SEGUNDOS
  shot NOME.png                   captura (espera ficar pronta)
  expect NOME.png X Y RRGGBB      pixel da captura (em pixels físicos)
  expect-png ARQUIVO X Y RRGGBB   pixel de um PNG da pasta temporária do teste (ex.: um
                                  print do grim em home/g.png)
  expect-size ARQUIVO L A         tamanho de um PNG da pasta temporária do teste
  expect-file-not ARQUIVO TEXTO   o arquivo existe e NÃO contém o texto
  require PROGRAMA                (só no começo) sem o programa no PATH, o cenário é
                                  pulado (ex.: ferramentas do Mesa)
  expect-file ARQUIVO TEXTO       o arquivo (relativo à pasta temporária do teste,
                                  ex.: settings.lua) contém o texto; sem TEXTO, só
                                  confere que existe
  config TEXTO-LUA                (só no começo) conteúdo do config.lua de teste
  env NOME=VALOR                  (só no começo) variável para o clover (ex.: CLOVER_HEADLESS_SCALE)
  rewrite-config TEXTO-LUA        troca o config.lua no meio do cenário (testa a recarga)
  args OPÇÕES                     (só no começo) opções a mais para o clover (ex.: --greeter)
  expect-exit                     o clover tem que terminar (até 5 s) — ex.: login aceito
  png NOME L A RRGGBB RRGGBB      (só no começo) cria NOME.png (metade esquerda de uma
                                  cor, direita de outra); no config, use $RUNTIME/NOME.png;
                                  `png home/foto.png ...` põe no HOME de teste
  mkdir CAMINHO / touch CAMINHO   (só no começo) cria pasta/arquivo no HOME de teste
  write CAMINHO TEXTO             (só no começo) escreve TEXTO num arquivo da pasta
                                  temporária do teste (ex.: terminal.lua, home/x.sh;
                                  $RUNTIME vira a pasta)
                                  (os apps de teste nunca veem o seu HOME de verdade)
  app ID|Nome|Comando             (só no começo) um app instalado de teste (.desktop);
                                  o clover só enxerga os apps de teste, nunca os do sistema
  qualquer outra linha            vai para o clover (move, down, up, click, scroll, action, exec,
                                  combo Mod4+y = um atalho do clover, como apertar as teclas;
                                  scroll 15 = um clique da rodinha para baixo; key-down
                                  Super_L = tecla presa; release-keys = soltar todas, como
                                  quando a janela do --winit perde o foco; press NOME =
                                  apertar e soltar pelo caminho de uma tecla de verdade
                                  (atalhos, tela bloqueada), ex.: press XF86AudioMute;
                                  hold NOME / unhold NOME = segurar e soltar;
                                  idle-for 300 = fingir 300 s sem teclado nem mouse;
                                  activate TITULO valid|invalid = pedido de ativação
                                  de janela com ou sem permissão)
"""
import os, shutil, subprocess, sys, tempfile, time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
BIN = ROOT / "target" / "debug"

try:
    from PIL import Image
except ImportError:
    Image = None


def wait_for_file(target: Path) -> Path | None:
    """Espera até 10 s um arquivo que um programa do cenário ainda está gravando."""
    for _ in range(500):
        if target.exists() and target.stat().st_size > 0:
            time.sleep(0.05)
            return target
        time.sleep(0.02)
    return None


def start_private_bus(env: dict) -> int | None:
    """Sobe um dbus-daemon só para o cenário e põe o endereço em `env`. Devolve o PID."""
    env.pop("DBUS_SESSION_BUS_ADDRESS", None)
    if not shutil.which("dbus-daemon"):
        return None
    out = subprocess.run(
        ["dbus-daemon", "--session", "--fork", "--print-address=1", "--print-pid=1"],
        capture_output=True, text=True, env=env,
    )
    lines = out.stdout.split()
    if out.returncode != 0 or len(lines) < 2:
        return None
    env["DBUS_SESSION_BUS_ADDRESS"] = lines[0]
    env["CLOVER_TRAY"] = "1"
    return int(lines[1])


def run_scenario(path: Path) -> list[str]:
    errors = []
    out_dir = ROOT / "target" / "ui-test" / path.stem
    if out_dir.exists():
        shutil.rmtree(out_dir)
    out_dir.mkdir(parents=True)
    runtime = Path(tempfile.mkdtemp(prefix="clover-ui-"))
    os.chmod(runtime, 0o700)
    lines = [l.rstrip("\n") for l in path.read_text().splitlines()]
    config = "\n".join(l[len("config "):] for l in lines if l.startswith("config "))
    config = config.replace("$RUNTIME", str(runtime))
    # HOME de teste: os apps (arquivos, configurações) nunca veem o HOME de verdade.
    home = runtime / "home"
    home.mkdir()
    for l in lines:
        if l.startswith("png "):
            name, w, h, left, right = l[4:].split()
            if Image is not None:
                img = Image.new("RGB", (int(w), int(h)), "#" + left)
                img.paste(Image.new("RGB", (int(w) // 2, int(h)), "#" + right), (int(w) // 2, 0))
                target = runtime / name
                target.parent.mkdir(parents=True, exist_ok=True)
                img.save(target)
    (runtime / "config.lua").write_text(config or "return {}")
    for l in lines:
        if l.startswith("mkdir "):
            (home / l[6:].strip()).mkdir(parents=True, exist_ok=True)
        elif l.startswith("touch "):
            target = home / l[6:].strip()
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_text("test\n")

    for l in lines:
        if l.startswith("write "):
            name, _, text = l[6:].partition(" ")
            target = runtime / name
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_text(text.replace("$RUNTIME", str(runtime)) + "\n")

    # Apps de teste: o clover não vê os apps instalados no computador.
    share = runtime / "share"
    (share / "applications").mkdir(parents=True)
    for l in lines:
        if l.startswith("app "):
            app_id, name, command = l[4:].split("|", 2)
            (share / "applications" / f"{app_id.strip()}.desktop").write_text(
                f"[Desktop Entry]\nType=Application\nName={name.strip()}\nExec={command.strip()}\n"
            )

    env = dict(os.environ)
    for var in ("WAYLAND_DISPLAY", "DISPLAY", "WAYLAND_SOCKET"):
        env.pop(var, None)
    env.update({
        "XDG_RUNTIME_DIR": str(runtime),
        "CLOVER_CONFIG": str(runtime / "config.lua"),
        "CLOVER_DEBUG_CTL": "1",
        "PATH": f"{BIN}:{BIN / 'examples'}:{env.get('PATH', '')}",
        "RUST_LOG": "clover=info,smithay=warn",
        "XDG_DATA_HOME": str(share),
        # O que os apps guardam entre uma vez e outra (abas do gerenciador de
        # arquivos) também fica na pasta do teste, nunca na de quem usa a máquina.
        "XDG_STATE_HOME": str(runtime / "state"),
        "HOME": str(home),
        # Rede, Bluetooth, som e bateria inventados: nada do sistema é lido nem mudado.
        "CLOVER_SYSTEM_BACKEND": "fake",
        "XDG_DATA_DIRS": str(share),
        # A área de trabalho com ícones (clover-desktop) só no cenário dela
        # (`env CLOVER_DESKTOP=1`): nos outros, o fundo continua só o papel de parede.
        "CLOVER_DESKTOP": "0",
    })
    for l in lines:
        if l.startswith("env "):
            k, _, v = l[4:].partition("=")
            env[k.strip()] = v.strip()
    # D-Bus só deste cenário: a bandeja do clover e os apps de teste nunca encostam no
    # barramento da sessão de verdade. Sem dbus-daemon, sem bandeja (e nenhum D-Bus).
    bus_pid = start_private_bus(env)
    log = open(out_dir / "clover.log", "w")
    extra = [a for l in lines if l.startswith("args ") for a in l[5:].split()]
    proc = subprocess.Popen([str(BIN / "clover"), "--headless", *extra], env=env, stdout=log, stderr=subprocess.STDOUT)
    expected_exit = False
    try:
        # O socket aparece quando o clover está pronto.
        sock = None
        for _ in range(100):
            socks = [p for p in runtime.iterdir() if p.name.startswith("wayland-") and not p.name.endswith(".lock")]
            if socks:
                sock = socks[0].name
                break
            if proc.poll() is not None:
                return [f"clover terminou antes de abrir o socket (ver {out_dir}/clover.log)"]
            time.sleep(0.05)
        if not sock:
            return ["o socket do clover não apareceu"]
        ctl = runtime / f"clover-ctl-{sock}"
        time.sleep(0.3)

        def send(cmd: str):
            # Espera o clover ler o comando anterior (até 10 s: na partida, com a
            # máquina ocupada, ele pode demorar; sobrescrever o arquivo antes disso
            # perderia o comando anterior).
            for _ in range(1000):
                if not ctl.exists():
                    break
                time.sleep(0.01)
            # Escreve num arquivo à parte e renomeia (atômico): o clover nunca lê o
            # arquivo pela metade (senão o comando se perderia).
            tmp = runtime / "ctl.tmp"
            tmp.write_text(cmd + "\n")
            os.replace(tmp, ctl)
            time.sleep(0.08)

        for n, line in enumerate(lines, 1):
            line = line.strip()
            if not line or line.startswith("#") or line.startswith(("config ", "env ", "app ", "png ", "mkdir ", "touch ", "args ", "write ", "require ")):
                continue
            word, _, rest = line.partition(" ")
            if word == "sleep":
                time.sleep(float(rest))
            elif word == "rewrite-config":
                (runtime / "config.lua").write_text(rest.replace("$RUNTIME", str(runtime)))
            elif word == "shot":
                target = out_dir / rest
                send(f"shot {target}")
                # Espera até 10 s (a máquina pode estar ocupada compilando).
                for _ in range(500):
                    if target.exists():
                        break
                    time.sleep(0.02)
                else:
                    errors.append(f"{path.name}:{n}: a captura {rest} não saiu")
                time.sleep(0.05)
            elif word == "expect-exit":
                expected_exit = True
                try:
                    proc.wait(timeout=5)
                except subprocess.TimeoutExpired:
                    errors.append(f"{path.name}:{n}: o clover não terminou")
            elif word == "expect-file":
                name, _, text = rest.partition(" ")
                target = runtime / name
                if not text:
                    # Sem texto: só confere que o arquivo existe (vale para imagens).
                    if not target.exists():
                        errors.append(f"{path.name}:{n}: {name} não existe")
                    continue
                content = target.read_text() if target.exists() else ""
                if text not in content:
                    errors.append(f"{path.name}:{n}: {name} não contém {text!r}")
            elif word == "expect-file-not":
                name, _, text = rest.partition(" ")
                target = runtime / name
                if not target.exists():
                    errors.append(f"{path.name}:{n}: {name} não existe")
                elif text in target.read_text():
                    errors.append(f"{path.name}:{n}: {name} contém {text!r}")
            elif word == "expect-png":
                name, x, y, color = rest.split()
                if Image is None:
                    continue
                target = wait_for_file(runtime / name)
                if target is None:
                    errors.append(f"{path.name}:{n}: {name} não existe")
                    continue
                img = Image.open(target).convert("RGB")
                got = "%02X%02X%02X" % img.getpixel((int(x), int(y)))
                if got != color.upper():
                    errors.append(f"{path.name}:{n}: {name} ({x},{y}) = #{got}, esperado #{color.upper()}")
            elif word == "expect-size":
                name, w, h = rest.split()
                if Image is None:
                    continue
                target = wait_for_file(runtime / name)
                if target is None:
                    errors.append(f"{path.name}:{n}: {name} não existe")
                    continue
                got = Image.open(target).size
                if got != (int(w), int(h)):
                    errors.append(f"{path.name}:{n}: {name} tem {got[0]}x{got[1]}, esperado {w}x{h}")
            elif word == "expect":
                name, x, y, color = rest.split()
                if Image is None:
                    continue
                if not (out_dir / name).exists():
                    errors.append(f"{path.name}:{n}: a captura {name} não existe")
                    continue
                img = Image.open(out_dir / name).convert("RGB")
                got = "%02X%02X%02X" % img.getpixel((int(x), int(y)))
                if got != color.upper():
                    errors.append(f"{path.name}:{n}: {name} ({x},{y}) = #{got}, esperado #{color.upper()}")
            else:
                send(line)
        if proc.poll() is not None and not expected_exit:
            errors.append(f"clover terminou durante o cenário (código {proc.returncode})")
    finally:
        proc.terminate()
        try:
            proc.wait(timeout=3)
        except subprocess.TimeoutExpired:
            proc.kill()
        log.close()
        if bus_pid:
            try:
                os.kill(bus_pid, 15)
            except ProcessLookupError:
                pass
        shutil.rmtree(runtime, ignore_errors=True)
    if not errors and not os.environ.get("CLOVER_UI_KEEP"):
        shutil.rmtree(out_dir, ignore_errors=True)
    return errors


def missing_programs(path: Path) -> list[str]:
    """Os programas das linhas `require` que não estão no PATH."""
    lines = path.read_text().splitlines()
    wanted = [l[len("require "):].strip() for l in lines if l.startswith("require ")]
    return [p for p in wanted if shutil.which(p) is None]


def main():
    flt = sys.argv[1] if len(sys.argv) > 1 else ""
    build = subprocess.run(["cargo", "build", "-q", "--workspace"], cwd=ROOT)
    examples = subprocess.run(["cargo", "build", "-q", "-p", "clover-ui", "--examples"], cwd=ROOT)
    if build.returncode != 0 or examples.returncode != 0:
        sys.exit(1)
    if Image is None:
        print("aviso: sem o Pillow (python3-pil), as linhas 'expect' são puladas")
    scenarios = sorted(p for p in (ROOT / "tests" / "ui").glob("*.scn") if flt in p.stem)
    failed = 0
    for scn in scenarios:
        t0 = time.time()
        missing = missing_programs(scn)
        if missing:
            print(f"{scn.stem}: pulado (falta {', '.join(missing)})")
            continue
        errors = run_scenario(scn)
        status = "ok" if not errors else "FALHOU"
        print(f"{scn.stem}: {status} ({time.time() - t0:.1f}s)")
        for e in errors:
            print(f"  {e}")
        failed += bool(errors)
    print(f"{len(scenarios) - failed}/{len(scenarios)} cenários ok")
    sys.exit(1 if failed else 0)


if __name__ == "__main__":
    main()
