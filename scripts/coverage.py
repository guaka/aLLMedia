"""Measure Rust and AppKit source line coverage on macOS."""
import argparse
import json
import os
from pathlib import Path
import subprocess
import tempfile


def measure(directory, tools, binaries):
    profile = directory / 'merged.profdata'
    subprocess.run([tools / 'llvm-profdata', 'merge', '-sparse', '-o', profile,
                    *directory.glob('*.profraw')], check=True)
    objects = [arg for binary in binaries for arg in ('-object', binary)]
    report = subprocess.check_output([tools / 'llvm-cov', 'export', '-summary-only',
                                      '-instr-profile', profile, *objects])
    lines = [file['summary']['lines'] for file in json.loads(report)['data'][0]['files']
             if Path(file['filename']).resolve().is_relative_to(Path.cwd() / 'src')]
    return sum(row['covered'] for row in lines), sum(row['count'] for row in lines)


def rust(directory):
    env = dict(os.environ, RUSTFLAGS='-C instrument-coverage',
               LLVM_PROFILE_FILE=str(directory / '%m-%p.profraw'))
    run = subprocess.run(['cargo', 'test', '--locked', '--tests', '--message-format=json-render-diagnostics'],
                         stdout=subprocess.PIPE, env=env)
    if run.returncode:
        print(run.stdout.decode(errors='replace'))
        run.check_returncode()
    artifacts = (json.loads(line) for line in run.stdout.splitlines() if line.startswith(b'{'))
    tests = [item for item in artifacts
             if item['reason'] == 'compiler-artifact' and item['profile']['test'] and item['executable']]
    binaries = [item['executable'] for item in tests]
    if args.live_archive or args.real_model:
        desktop = next(item['executable'] for item in tests if 'bin' in item['target']['kind'])
    if args.live_archive:
        subprocess.run([desktop, '--ignored', '--exact', 'archive::tests::live_archive_metadata'],
                       env=env, check=True)
    if args.real_model:
        library = next(item['executable'] for item in tests if 'lib' in item['target']['kind'])
        env.pop('MEDIA_FINDER_KEYWORDS_ONLY')
        with tempfile.TemporaryDirectory() as home:
            subprocess.run([library, '--ignored', '--exact', 'inference::tests::real_model'],
                           env=dict(env, HOME=home), check=True)
            subprocess.run([desktop, '--ignored', '--exact', 'session::desktop_model_reply'],
                           env=dict(env, HOME=home), check=True)
    lib = Path(subprocess.check_output(['rustc', '--print', 'target-libdir'], text=True).strip())
    return measure(directory, lib.parent / 'bin', binaries)


def native(directory):
    env = dict(os.environ, COVERAGE_DIR=str(directory),
               LLVM_PROFILE_FILE=str(directory / '%m-%p.profraw'))
    subprocess.run(['sh', 'scripts/check-native.sh'], env=env, check=True)
    tools = Path(subprocess.check_output(['xcrun', '--find', 'llvm-cov'], text=True).strip()).parent
    return measure(directory, tools, [directory / 'reader', directory / 'check-controls'])


parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument('--live-archive', action='store_true',
                    help='also check public Archive search and torrent metadata over HTTPS')
parser.add_argument('--real-model', action='store_true',
                    help='also test the verified model and runtime installed by scripts/setup.sh')
args = parser.parse_args()
os.chdir(Path(__file__).resolve().parents[1])
os.environ['MEDIA_FINDER_KEYWORDS_ONLY'] = '1'
with tempfile.TemporaryDirectory() as work:
    root = Path(work)
    results = {}
    for label, run in [('Rust', rust), ('Native macOS', native)]:
        (root / label).mkdir()
        results[label] = run(root / label)

covered_total, line_total = map(sum, zip(*results.values()))
results['Overall'] = covered_total, line_total
summary = ['### Source line coverage', '| Code | Covered lines | Coverage |', '|---|---:|---:|']
for label, (covered, total) in results.items():
    percent = f'{covered / total:.2%}'
    summary.append(f'| {label} | {covered} / {total} | {percent} |')
print('\n'.join(summary))
if 'GITHUB_STEP_SUMMARY' in os.environ:
    with open(os.environ['GITHUB_STEP_SUMMARY'], 'a') as stream:
        print('\n'.join(summary), file=stream)
if 'GITHUB_OUTPUT' in os.environ:
    with open(os.environ['GITHUB_OUTPUT'], 'a') as stream:
        print(f'percent={covered_total / line_total:.2%}', file=stream)
