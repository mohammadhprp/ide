# Security

Report vulnerabilities privately through [GitHub security advisories](https://github.com/mohammadhprp/ide/security/advisories/new) when enabled, or contact the maintainer privately through [their profile](https://github.com/mohammadhprp). Include the commit or version, macOS version, impact and a minimal reproduction. Redact credentials and private source code.

Use Git and hosting commands only in trusted repositories. They inherit local tool configuration. Recovery files can contain unsaved source code. Before installation, ide compares the archive with GitHub's SHA-256 asset digest and the release checksum, then checks the bundle ID, version, executable and macOS code signature. Builds use ad hoc signing. This checks integrity but does not authenticate a Developer ID. The release account and GitHub remain trusted. Installation requires an explicit restart action.
