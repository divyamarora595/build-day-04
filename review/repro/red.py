import subprocess, json, sys
W='/tmp/wk-review/target/release/whykilled'
cases = [
 ['curl','https://user:S3CRETPW@example.com/x'],
 ['curl','-u','admin:S3CRETPW','x'],
 ['curl','-H','Authorization: Basic S3CRETB64','x'],
 ['curl','-H','Authorization: Bearer S3CRETTOK','x'],
 ['curl','-H','X-Api-Key: S3CRETKEY','x'],
 ['mysql','-pS3CRETPW','-h','x'],
 ['mysql','-u','root','-p','S3CRETPW'],
 ['psql','postgres://u:S3CRETPW@h/db'],
 ['aws','--secret-access-key','S3CRETAWS'],
 ['sh','-c','export PGPASSWORD=S3CRETPW; true'],
 ['sh','-c','curl --header "Authorization: Basic S3CRETB64"'],
 ['cmd','--passwd','S3CRETPW'],
 ['cmd','--pwd','S3CRETPW'],
 ['cmd','--credentials','S3CRETPW'],
 ['cmd','--api_key','S3CRETPW'],
 ['cmd','--access-token','S3CRETPW'],
 ['cmd','TOKEN = S3CRETPW'],
 ['cmd','--token','--verbose','S3CRETPW'],
 ['cmd','ghp_S3CRETGITHUBTOKEN1234567890'],
 ['git','clone','https://ghp_S3CRETGITHUB@github.com/a/b'],
 ['cmd','--password\x3dS3CRETPW'],
 ['cmd','secret:S3CRETPW'],
 ['cmd','--sk','S3CRETPW'],
 ['cmd','-H','Cookie: session=S3CRETPW'],
 ['cmd','--data','{"password":"S3CRETPW"}'],
 ['cmd','--data','{"password": "S3CRETPW"}'],
]
for c in cases:
    subprocess.run([W]+c,capture_output=True)
    d=json.load(open('whykilled-report.json'))
    print(('LEAK ' if 'S3CRET' in d['command'] else 'ok   ')+d['command'])
