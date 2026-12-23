# The one tool of an agent under trial, `shell`, as an MCP server: serve.py BOX SURFACES ARM WORK LOG.
import sys,json,subprocess,time
box,surfaces,arm,work,log=sys.argv[1:6]
tool={"name":"shell","description":"Runs a bash script and returns its output. It starts in the directory /work, which holds the user's files. Files in /work and /tmp stay between calls, variables do not. There is no network.","inputSchema":{"type":"object","properties":{"script":{"type":"string"}},"required":["script"]}}
for line in sys.stdin:
    m=json.loads(line)
    if "id" not in m: continue
    k=m["method"];r={}
    if k=="initialize": r={"protocolVersion":m["params"]["protocolVersion"],"capabilities":{"tools":{}},"serverInfo":{"name":"box","version":"1"}}
    elif k=="tools/list": r={"tools":[tool]}
    elif k=="tools/call":
        t=time.time();s=m["params"]["arguments"].get("script","")
        try:
            p=subprocess.run([box,surfaces,arm,work],input=s.encode(),stdout=subprocess.PIPE,stderr=subprocess.STDOUT,timeout=60);o=p.stdout.decode("utf8","replace");c=p.returncode
        except subprocess.TimeoutExpired: o="timed out after 60 s";c=124
        full=len(o)
        if full>30000: o=o[:15000]+f"\n... {full-30000} characters left out ...\n"+o[-15000:]
        open(log,"a").write(json.dumps({"script":s,"exit":c,"chars":full,"secs":round(time.time()-t,3),"out":o})+"\n")
        r={"content":[{"type":"text","text":(o or "(no output)")+(f"\n[exit {c}]" if c else "")}],"isError":False}
    print(json.dumps({"jsonrpc":"2.0","id":m["id"],"result":r}),flush=True)
