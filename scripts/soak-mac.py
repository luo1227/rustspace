"""Cycle all eight pages in the native window, sampling only the test process."""
import json,os,pathlib,subprocess,sys,tempfile,time
with tempfile.TemporaryDirectory() as tmp:
    root=pathlib.Path(tmp)
    empty=root/'projects'
    empty.mkdir()
    env=dict(os.environ,RUSTSPACE_HOME=tmp,CARGO_HOME=str(root/'cargo'),RUSTUP_HOME=str(root/'rustup'))
    prefs=dict(roots=[str(empty)],auto=False,visual=dict(follow=True,accent=True,density='Balanced'))
    (root/'settings.json').write_text(json.dumps(prefs))
    helper=root/'footprint'
    subprocess.run(['cc','-O2',pathlib.Path(__file__).with_name('footprint.c'),'-o',helper],check=True)
    start=time.monotonic()
    proc=subprocess.Popen([sys.argv[1],'--bench-refresh',empty,'36'],env=env,stdout=subprocess.PIPE,text=True)
    for second in [2,6,10,14,18,22,26,30,34]:
        time.sleep(max(0,second-(time.monotonic()-start)))
        sample=subprocess.check_output([helper,str(proc.pid)],text=True)
        print(second,'s',sample.strip(),flush=True)
    output,_=proc.communicate(timeout=10)
    assert proc.returncode==0
    print(output.strip())
