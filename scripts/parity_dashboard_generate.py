#!/usr/bin/env python3
from __future__ import annotations

import json
from pathlib import Path

def main() -> None:
    root = Path.cwd()
    matrix_path = root / "docs/platform-parity-matrix.json"
    registry_path = root / "docs/pdf-parity-registry.json"

    matrix_data = json.loads(matrix_path.read_text(encoding="utf-8"))
    registry_data = json.loads(registry_path.read_text(encoding="utf-8"))

    capabilities = matrix_data.get("capabilities", [])
    platforms = matrix_data.get("platforms", [])

    status_counts = {
        "supported": 0,
        "plan-only": 0,
        "documented-limitation": 0,
        "external-gate": 0,
    }

    total_expected = len(capabilities) * len(platforms)
    total_counted = 0

    for cap in capabilities:
        support_map = cap.get("support_by_platform", {})
        for plat in platforms:
            p_data = support_map.get(plat, {})
            st = p_data.get("status")
            if st in status_counts:
                status_counts[st] += 1
            total_counted += 1
            if st == "external-gate":
                assert "external_gate" in p_data, f"Capability {cap['id']} platform {plat} labeled external-gate must have external_gate description"

    assert total_counted == total_expected, f"Sum mismatch: counted {total_counted}, expected {total_expected}"
    sum_statuses = sum(status_counts.values())
    assert sum_statuses == total_expected, f"Status sum {sum_statuses} != total expected {total_expected}"

    families = registry_data.get("families", [])
    claims = registry_data.get("claims", [])

    family_support_counts: dict[str, int] = {}
    for fam in families:
        lvl = fam.get("default_support_level")
        family_support_counts[lvl] = family_support_counts.get(lvl, 0) + 1

    dashboard = {
        "matrix_version": matrix_data.get("matrix_version"),
        "registry_version": registry_data.get("registry_version"),
        "platform_status_counts": status_counts,
        "total_capabilities": len(capabilities),
        "total_platforms": len(platforms),
        "total_pdf_families": len(families),
        "total_pdf_claims": len(claims),
        "family_support_level_counts": family_support_counts,
    }

    out_dir = root / "target/platform-reports"
    out_dir.mkdir(parents=True, exist_ok=True)

    json_out = out_dir / "parity-dashboard.json"
    json_out.write_text(json.dumps(dashboard, indent=2), encoding="utf-8")

    md_lines = [
        "# Fe Reader Parity Dashboard",
        "",
        f"- **Matrix Version**: {matrix_data.get('matrix_version')}",
        f"- **Registry Version**: {registry_data.get('registry_version')}",
        "",
        "## Platform Parity Status Counts",
        "",
        f"- **Supported**: {status_counts['supported']}",
        f"- **Plan-only**: {status_counts['plan-only']}",
        f"- **Documented Limitation**: {status_counts['documented-limitation']}",
        f"- **External Gate**: {status_counts['external-gate']}",
        f"- **Total Platform Entries**: {total_counted}",
        "",
        "## PDF Parity Families",
        "",
        f"- **Total PDF Families**: {len(families)}",
        f"- **Total PDF Claims**: {len(claims)}",
        "",
        "### Family Support Levels",
        "",
    ]
    for lvl, count in family_support_counts.items():
        md_lines.append(f"- `{lvl}`: {count}")

    md_out = out_dir / "parity-dashboard.md"
    md_out.write_text("\n".join(md_lines) + "\n", encoding="utf-8")

    print("parity dashboard: ok")

if __name__ == "__main__":
    main()
