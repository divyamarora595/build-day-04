import pty, os, sys, time, select, signal
def run(argv, send_after=1.0, extra=None, wait=6):
    pid, fd = pty.fork()
    if pid == 0:
        os.execvp(argv[0], argv)
    out = b''
    t0 = time.time(); sent = False
    status = None
    while time.time()-t0 < wait:
        r,_,_ = select.select([fd],[],[],0.1)
        if r:
            try: d = os.read(fd, 4096)
            except OSError: d = b''
            if not d: 
                pass
            out += d
        if not sent and time.time()-t0 > send_after:
            os.write(fd, b'\x03'); sent = True; ts=time.time()
        p, st = os.waitpid(pid, os.WNOHANG)
        if p:
            status = st; break
    else:
        os.kill(pid, 9); os.waitpid(pid,0); status='TIMEOUT(hung after ^C)'
    if status != 'TIMEOUT(hung after ^C)':
        status = ('signal %d'%os.WTERMSIG(status)) if os.WIFSIGNALED(status) else ('exit %d'%os.WEXITSTATUS(status))
    return status, out.decode(errors='replace'), time.time()-t0
W='/tmp/wk-review/target/release/whykilled'
cases = {
 'bare sleep':  ['sleep','30'],
 'wk sleep':    [W,'sleep','30'],
 'bare bash -c sleep;echo AFTER': ['bash','-c','sleep 30; echo AFTER'],
 'wk inside bash -c; echo AFTER': ['bash','-c',W+' sleep 30; echo AFTER'],
 'bare python KeyboardInterrupt': ['python3','-c','import time;time.sleep(30)'],
 'wk python KeyboardInterrupt': [W,'python3','-c','import time;time.sleep(30)'],
 'wk setsid-child (own session)': [W,'python3','-c','import os,time;os.setsid();time.sleep(8)'],
 'bare setsid-child': ['python3','-c','import os,time;os.setsid();time.sleep(8)'],
 'wk trap-INT-and-exit-0': [W,'sh','-c','trap "echo caught; exit 0" INT; sleep 30 & wait'],
}
for k,v in cases.items():
    print(k, '->', run(v))
