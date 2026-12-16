"""Exercise eligibility and security policies with the experimental plugin installed."""
import argparse
import os
from pathlib import Path
import secrets
import shutil

from compare import FLAGS, install, options
from fixture import cp
import cluster
from layers import launch
from ml_access import client
from standard_fetch import exercise


def parity(arm):
    os.environ['LAYER_JVM'] = options(arm)
    with launch(install(arm)):
        password = 'Aa7!' + secrets.token_hex(24)
        exercise(client(cp.TLS,os.environ['PRESSURE_ADMIN_PASSWORD'],cp.BASE),
                 client(cp.TLS,password,cp.BASE),password,True)
        print(arm, 'passed', flush=True)


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('--cluster',action='store_true')
    cli.add_argument('--arms',nargs='+',default=[*FLAGS,'all'],choices=[*FLAGS,'all','adaptive','encoding','selected','final','compat'])
    args = cli.parse_args()
    for arm in args.arms:
        if args.cluster:
            install(arm)
            shutil.copyfile('base32.so',Path('repo-sec/plugins/accelerated-search/native/linux-x86_64/liblucene_ffi.so'))
            cluster.options = options
            cluster.run(arm)
        else:
            parity(arm)
