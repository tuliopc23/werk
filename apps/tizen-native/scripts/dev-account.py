"""Writes the account a build for one's own TV signs in with."""

import json
import os
import sys

names = {"server": "WERK_SERVER", "user": "WERK_USER", "password": "WERK_PASSWORD"}
missing = [env for env in names.values() if not os.environ.get(env)]
if missing:
    sys.exit("set " + ", ".join(missing))
account = {key: os.environ[env] for key, env in names.items()}
account["video"] = os.environ.get("WERK_VIDEO", "")
with open(sys.argv[1], "w") as out:
    json.dump(account, out)
print("wrote " + sys.argv[1])
