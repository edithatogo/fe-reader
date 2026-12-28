#!/usr/bin/env python3
import hashlib
from pathlib import Path
import re
import sys

import yaml
ROOT = Path(__file__).resolve().parents[1]
failures = []
workflow_dir = ROOT / '.github' / 'workflows'
# Track AM: review the entire owner-only caller again before changing either pin.
MAINTENANCE_CALLER = 'local-agent-maintenance.yml'
MAINTENANCE_SHA256 = '5a31959aa1f7389fda66eb0a5a4b13a15148f5efb52bc1d5f1b84a2a9573a9e9'
required_names = {
    MAINTENANCE_CALLER,
    '00-pr-contracts.yml',
    '01-rust-stable.yml',
    '02-security-supply-chain.yml',
    '03-cross-platform-smoke.yml',
    '04-api-compatibility.yml',
    '05-frontier-nightly.yml',
    '06-performance-nightly.yml',
    '07-release.yml',
    '08-docs-site.yml',
    '09-platform-tests.yml',
}
actual = {p.name for p in workflow_dir.glob('*.yml')} if workflow_dir.exists() else set()
missing = required_names - actual
for m in sorted(missing):
    failures.append(f'missing workflow {m}')
for wf in workflow_dir.glob('*.yml'):
    txt = wf.read_text(encoding='utf-8')
    if 'concurrency:' not in txt:
        failures.append(f'{wf.name} missing top-level concurrency')
    if 'runs-on:' in txt and 'timeout-minutes:' not in txt:
        failures.append(f'{wf.name} missing job timeout-minutes')
    if 'permissions:\n  contents: read' not in txt:
        failures.append(f'{wf.name} must use read-only contents permission by default')
    for line in txt.splitlines():
        stripped = line.strip()
        if not (stripped.startswith('- uses:') or stripped.startswith('uses:')):
            continue
        uses_ref = stripped.removeprefix('- uses:').removeprefix('uses:').split('#', 1)[0].strip()
        if not re.search(r'@[0-9a-f]{40}$', uses_ref) and 'ALLOW_VERSION_TAGS_DURING_BOOTSTRAP' not in stripped:
            failures.append(f'{wf.name} action use must be SHA pinned or carry bootstrap marker: {uses_ref}')
    if 'id-token: write' in txt and 'attest' not in txt and 'release' in wf.name:
        failures.append(f'{wf.name} grants id-token without attestation step')
    if wf.name == MAINTENANCE_CALLER:
        if wf.is_symlink() or hashlib.sha256(txt.encode('utf-8')).hexdigest() != MAINTENANCE_SHA256:
            failures.append(f'{wf.name} differs from the reviewed maintenance caller')
    elif 'contents: write' in txt and 'release' not in wf.name:
        failures.append(f'{wf.name} has contents: write outside release workflow')
    for forbidden_permission in ['actions: write', 'checks: write', 'packages: write']:
        if forbidden_permission in txt:
            failures.append(f'{wf.name} grants forbidden permission: {forbidden_permission}')

    if wf.name in {
        '00-pr-contracts.yml',
        '01-rust-stable.yml',
        '02-security-supply-chain.yml',
        '03-cross-platform-smoke.yml',
        '04-api-compatibility.yml',
        '09-platform-tests.yml',
    }:
        if 'continue-on-error: true' in txt:
            failures.append(f'{wf.name} is a stable lane and must not continue-on-error')
        if 'pull_request:' not in txt or 'push:' not in txt or 'branches: [main]' not in txt:
            failures.append(f'{wf.name} stable lane must run on pull_request and push to main')

    if wf.name in {'05-frontier-nightly.yml', '06-performance-nightly.yml'}:
        if 'pull_request:' in txt or 'push:' in txt:
            failures.append(f'{wf.name} frontier lane must not run on PR/push')
        if 'workflow_dispatch:' not in txt or 'schedule:' not in txt:
            failures.append(f'{wf.name} frontier lane must be manual and scheduled')
        if 'continue-on-error: true' not in txt:
            failures.append(f'{wf.name} frontier lane must be isolated with continue-on-error')
        if 'permissions:\n  contents: read' not in txt:
            failures.append(f'{wf.name} frontier lane must use read-only contents permission')
        for forbidden_permission in ['contents: write', 'id-token: write', 'packages: write']:
            if forbidden_permission in txt:
                failures.append(f'{wf.name} frontier lane grants forbidden permission: {forbidden_permission}')
        if wf.name == '05-frontier-nightly.yml' and 'actions/upload-artifact' in txt:
            failures.append(f'{wf.name} frontier lane must not upload artifacts during bootstrap')
        if wf.name == '06-performance-nightly.yml':
            for token in ['actions/upload-artifact', 'artifacts/perf/**', 'if-no-files-found: warn', 'retention-days:']:
                if token not in txt:
                    failures.append(f'{wf.name} performance evidence upload missing token: {token}')

    if wf.name == '07-release.yml':
        wf_doc = yaml.safe_load(txt)
        if 'workflow_dispatch:' not in txt:
            failures.append('07-release.yml must be manually dispatched during bootstrap')
        if 'bash scripts/release_evidence_check.sh' not in txt:
            failures.append('07-release.yml must produce release evidence')
        if 'python3 scripts/release_matrix_check.py' not in txt:
            failures.append('07-release.yml must validate release package matrix')
        if 'bash scripts/release_readiness_check.sh' not in txt:
            failures.append('07-release.yml must run release readiness')
        if 'target_platforms:' not in txt or 'FE_RELEASE_TARGETS: ${{ inputs.target_platforms }}' not in txt:
            failures.append('07-release.yml must expose explicit release target platform scope')
        if 'cargo install cargo-cyclonedx --locked' not in txt:
            failures.append('07-release.yml must install cargo-cyclonedx before public release SBOM checks')
        for command in [
            'bash scripts/sbom_audit.sh',
            'bash scripts/generate_provenance_attestation.sh',
            'bash scripts/signing_readiness_check.sh',
            'python3 scripts/release_provenance_check.py',
        ]:
            if command not in txt:
                failures.append(f'07-release.yml missing release provenance command: {command}')
        if 'actions/upload-artifact' not in txt or 'target/release-evidence/**' not in txt:
            failures.append('07-release.yml must upload release evidence artifacts')
        if 'if-no-files-found: error' not in txt:
            failures.append('07-release.yml must fail when release evidence artifact files are missing')
        if 'retention-days:' not in txt:
            failures.append('07-release.yml must set release evidence retention-days')
        for secret_name in [
            'FE_WINDOWS_SIGNING_CERT',
            'FE_WINDOWS_SIGNING_PASSWORD',
            'FE_MACOS_DEVELOPER_ID_CERT',
            'FE_MACOS_NOTARY_PROFILE',
            'FE_LINUX_SIGNING_KEY',
            'FE_ANDROID_UPLOAD_KEYSTORE',
            'FE_ANDROID_UPLOAD_KEYSTORE_PASSWORD',
            'FE_IOS_DISTRIBUTION_CERT',
            'FE_IOS_APPSTORE_CONNECT_KEY',
        ]:
            if f'secrets.{secret_name}' not in txt:
                failures.append(f'07-release.yml missing strict release secret binding: {secret_name}')
        if not isinstance(wf_doc, dict) or "jobs" not in wf_doc:
            failures.append("07-release.yml must parse as workflow yaml")
        else:
            release_job = wf_doc["jobs"].get("release-readiness", {})
            env = release_job.get("env", {}) if isinstance(release_job, dict) else {}
            for secret_name in [
                'FE_WINDOWS_SIGNING_CERT',
                'FE_WINDOWS_SIGNING_PASSWORD',
                'FE_MACOS_DEVELOPER_ID_CERT',
                'FE_MACOS_NOTARY_PROFILE',
                'FE_LINUX_SIGNING_KEY',
                'FE_ANDROID_UPLOAD_KEYSTORE',
                'FE_ANDROID_UPLOAD_KEYSTORE_PASSWORD',
                'FE_IOS_DISTRIBUTION_CERT',
                'FE_IOS_APPSTORE_CONNECT_KEY',
            ]:
                if secret_name not in env:
                    failures.append(f'07-release.yml missing env binding for {secret_name}')

    if wf.name == '08-docs-site.yml':
        wf_doc = yaml.safe_load(txt)
        if not isinstance(wf_doc, dict) or "jobs" not in wf_doc:
            failures.append("08-docs-site.yml must parse as workflow yaml")
        else:
            jobs = wf_doc["jobs"]
            build = jobs.get("build", {})
            deploy = jobs.get("deploy", {})
            if build.get("name") != "Build Starlight docs":
                failures.append("08-docs-site.yml build job name mismatch")
            if deploy.get("name") != "Deploy Starlight docs":
                failures.append("08-docs-site.yml deploy job name mismatch")
            build_steps = build.get("steps", [])
            deploy_steps = deploy.get("steps", [])
            build_uses = {step.get("uses") for step in build_steps if isinstance(step, dict)}
            deploy_uses = {step.get("uses") for step in deploy_steps if isinstance(step, dict)}
            for action in [
                'actions/checkout@v7 # ALLOW_VERSION_TAGS_DURING_BOOTSTRAP',
                'actions/setup-node@v7 # ALLOW_VERSION_TAGS_DURING_BOOTSTRAP',
                'actions/configure-pages@v6 # ALLOW_VERSION_TAGS_DURING_BOOTSTRAP',
                'actions/upload-pages-artifact@v5 # ALLOW_VERSION_TAGS_DURING_BOOTSTRAP',
                'actions/deploy-pages@v5 # ALLOW_VERSION_TAGS_DURING_BOOTSTRAP',
            ]:
                if action not in txt:
                    failures.append(f'08-docs-site.yml missing docs site action: {action}')
            if 'pages: write' not in txt or 'id-token: write' not in txt:
                failures.append('08-docs-site.yml missing Pages deployment permissions')
            if build.get("timeout-minutes") != 15 or deploy.get("timeout-minutes") != 15:
                failures.append("08-docs-site.yml timeout-minutes mismatch")
            if build.get("permissions", {}).get("contents") != "read":
                failures.append("08-docs-site.yml build permissions mismatch")
            if deploy.get("permissions", {}).get("pages") != "write" or deploy.get("permissions", {}).get("id-token") != "write":
                failures.append("08-docs-site.yml deploy permissions mismatch")

    for match in re.finditer(r'\bscripts/[A-Za-z0-9_.\-/]+', txt):
        script_rel = match.group(0).rstrip('",\'')
        if not (ROOT / script_rel).exists():
            failures.append(f'{wf.name} references missing script {script_rel}')

pr_contracts = workflow_dir / '00-pr-contracts.yml'
if pr_contracts.exists():
    txt = pr_contracts.read_text(encoding='utf-8')
    if 'python3 -m pip install -r requirements-ci.txt' not in txt:
        failures.append('00-pr-contracts.yml must install Python CI requirements')
    for command in [
        'python3 scripts/validate_schemas.py',
        'python3 scripts/contract_matrix_check.py',
        'python3 scripts/v8_static_contract_check.py',
        'python3 scripts/strict_contract_check.py',
        'python3 scripts/strict_mutation_contract_check.py',
        'python3 scripts/repository_ci_cd_check.py',
        'python3 scripts/frontier_ci_check.py',
        'python3 scripts/ci_policy_check.py',
        'python3 scripts/version_consistency_check.py',
        'python3 scripts/wave0_acceptance_check.py',
    ]:
        if command not in txt:
            failures.append(f'00-pr-contracts.yml missing hard gate: {command}')

stable_commands = {
    '01-rust-stable.yml': [
        'cargo metadata --format-version=1',
        'cargo fmt --all -- --check',
        'cargo test --workspace --all-targets',
        'cargo clippy --workspace --all-targets --all-features -- -D warnings',
    ],
    '02-security-supply-chain.yml': [
        'python3 -m pip install -r requirements-ci.txt',
        'bash scripts/security_policy_check.sh',
        'bash scripts/actions_security_gate.sh',
        'bash scripts/supply_chain_gate.sh',
    ],
    '03-cross-platform-smoke.yml': [
        'cargo metadata --format-version=1',
        'cargo test -p fe_reader_core -p fe_reader_pdf_model -p fe_reader_security -p fe_reader_cli',
        'cargo run -p fe_reader_cli -- doctor',
    ],
    '04-api-compatibility.yml': [
        'bash scripts/api_compat_check.sh',
        'bash scripts/public_api_snapshot_check.sh',
        'bash scripts/c_abi_snapshot_check.sh',
    ],
    '08-docs-site.yml': [
        'npm ci',
        'npm run build',
        'docs-site/package-lock.json',
    ],
    '09-platform-tests.yml': [
        'python3 -m pip install -r requirements-ci.txt',
        'bash scripts/linux_container_smoke.sh',
        'bash scripts/android_emulator_smoke.sh',
        'cargo check -p fe_reader_cli --target x86_64-apple-darwin',
        'cargo check -p fe_reader_uniffi --target aarch64-apple-ios-sim',
        'cargo test -p fe_reader_core -p fe_reader_pdf_model -p fe_reader_security -p fe_reader_cli',
    ],
}
for wf_name, commands in stable_commands.items():
    path = workflow_dir / wf_name
    if not path.exists():
        continue
    txt = path.read_text(encoding='utf-8')
    for command in commands:
        if command not in txt:
            failures.append(f'{wf_name} missing stable command: {command}')

frontier_commands = {
    '05-frontier-nightly.yml': [
        'toolchain: [beta, nightly]',
        'cargo +${{ matrix.toolchain }} check --workspace --all-targets',
        'bash scripts/miri_smoke.sh',
        'bash scripts/sanitizer_smoke.sh',
        'bash scripts/fuzz_smoke.sh',
        'bash scripts/gpu_frontier_smoke.sh',
        'bash scripts/differential_oracle_smoke.sh',
    ],
    '06-performance-nightly.yml': [
        'bash scripts/perf_smoke.sh',
        'bash scripts/toolchain_experiment_smoke.sh',
    ],
}
for wf_name, commands in frontier_commands.items():
    path = workflow_dir / wf_name
    if not path.exists():
        continue
    txt = path.read_text(encoding='utf-8')
    for command in commands:
        if command not in txt:
            failures.append(f'{wf_name} missing frontier command: {command}')
if failures:
    print('CI POLICY CHECK FAILED')
    for f in failures:
        print(f' - {f}')
    sys.exit(1)
print('ci policy check passed')
