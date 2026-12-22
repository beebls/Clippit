// Creates the latest.json that installed copies check for updates.
// Usage: node create-latest-json.mjs <version> <notes file> <assets dir> <output file>
import { readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';

const [version, notesFile, assetsDir, outputFile] = process.argv.slice(2);

function platform(asset) {
	return {
		signature: readFileSync(join(assetsDir, `${asset}.sig`), 'utf8').trim(),
		url: `https://github.com/${process.env.GITHUB_REPOSITORY}/releases/download/v${version}/${asset}`
	};
}

const latest = {
	version,
	notes: readFileSync(notesFile, 'utf8').trim(),
	pub_date: new Date().toISOString(),
	platforms: {
		'linux-x86_64': platform(`Clippit_${version}.AppImage.tar.gz`),
		'windows-x86_64': platform(`Clippit_${version}.msi.zip`)
	}
};

writeFileSync(outputFile, JSON.stringify(latest, null, 2) + '\n');
