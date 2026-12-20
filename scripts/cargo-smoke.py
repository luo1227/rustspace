"""Exercise a real Cargo build, preview and cleanup using only a temporary directory."""
import json, os, pathlib, subprocess, sys, tempfile, time
app = pathlib.Path(sys.argv[1]).resolve()
with tempfile.TemporaryDirectory() as path:
    base = pathlib.Path(path).resolve()
    repo = base / "demo"
    appdata = base / "rustspace"
    appdata.mkdir()
    env = dict(os.environ, CARGO_HOME=str(base / 'cargo'), RUSTSPACE_HOME=str(appdata))
    env.pop('CARGO_TARGET_DIR',None)
    env.pop('CARGO_BUILD_TARGET_DIR',None)
    env.pop('CARGO_BUILD_BUILD_DIR',None)
    subprocess.run(['cargo','new','--offline','--vcs','none',repo],cwd=base,env=env,check=True)
    def build():
        subprocess.run(['cargo','build','--offline'],cwd=repo,env=env,check=True)
        subprocess.run(['cargo','build','--release','--offline'],cwd=repo,env=env,check=True)
    build()
    target = repo/'target'
    assert (target/'debug').is_dir()
    (target/'demo-recording.mp4').write_text('preserve this file')
    ages = time.time() - 45*86400
    for file in repo.rglob('*'):
        os.utime(file,(ages,ages))
    # Let rustup inspection use only an empty test home.
    env['RUSTUP_HOME']=str(base/'toolchains')
    def run(mode):
        subprocess.run([app,mode],env=env,cwd=base,check=True)
    config = dict(roots=[str(base)],auto=True,protect=[str(repo)],days=[7,15,30])
    settings = appdata/'settings.json'
    for protected in [True,False]:
        if not protected: config['protect']=[]
        settings.write_text(json.dumps(config))
        run('--plan')
        assert (target/'debug/build').exists()
        run('--auto')
        for profile in ['debug','release']:
            assert (target/profile/'build').exists()==protected
        assert (target/'demo-recording.mp4').is_file()
        assert (repo/'src/main.rs').is_file()
        after = settings.read_bytes()
        run('--auto')
        assert settings.read_bytes()==after
    env.pop('RUSTUP_HOME')
    build()
    print('PASS: Cargo builds after cleanup, custom outputs survived, repeat run skipped.')
