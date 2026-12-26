import { spawnSync } from "node:child_process";
import { mkdtempSync } from "node:fs";
import {
	chmod,
	mkdir,
	mkdtemp,
	readdir,
	readFile,
	rm,
	writeFile,
} from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { onTestFinished } from "vitest";

const FEED = join(import.meta.dirname, "updater-feed.sh");
const PACKAGES = join(import.meta.dirname, "release-packages.sh");
const KEY = "the-private-key";

const REFUSE_THE_KEY = `if env | grep -q ${KEY}; then
	echo "$0 was given the signing key" >&2
	exit 1
fi
`;

const GH = `${REFUSE_THE_KEY}
case "$1 $2" in
	"run download")
		while [ "$1" != --dir ]; do shift; done
		cp -R "$ROOT/hashes/" "$2" ;;
	"release view")
		if [[ " $* " != *" --json assets"* ]]; then
			cat "$ROOT/is-draft"
			exit
		fi
		for file in "$ROOT"/release/*; do
			[ -e "$file" ] || continue
			hash=$(shasum -a 256 "$file" | cut -d ' ' -f 1)
			printf '{"name":"%s","digest":"sha256:%s"}\\n' "$(basename "$file")" "$hash"
		done | jq --slurp '{ assets: . }' ;;
	"release download")
		while [ "$1" != --pattern ]; do shift; done
		name=$2
		while [ "$1" != --dir ]; do shift; done
		cp "$ROOT/release/$name" "$2/$name" ;;
	"release upload")
		if [ -e "$ROOT/release/$(basename "$4")" ] && [[ " $* " != *" --clobber "* ]]; then
			exit 1
		fi
		cp "$4" "$ROOT/release/" ;;
esac
`;

const CARGO = `${REFUSE_THE_KEY}
while [ "$1" != -- ]; do shift; done
case "$2" in
	packages) cat "$ROOT/packages" ;;
	feed) cat "$6"/*.sig ;;
esac
`;

const BUN = `if [ "$TAURI_SIGNING_PRIVATE_KEY" != ${KEY} ]; then
	echo "no usable signing key" >&2
	exit 1
fi
for file; do :; done
echo "$(basename "$file") signed for $5" > "$file.sig"
`;

/** A tag's draft release after its builds, with a `gh` that keeps the release and the
 *  builds' hashes in folders, and stand-ins for the signer and for the feed tool, which
 *  prints the signatures it was given as the feed. */
export class BuiltDraft {
	private constructor(private readonly root: string) {}

	static async holding(...packages: readonly string[]): Promise<BuiltDraft> {
		const root = await mkdtemp(join(tmpdir(), "trunk-built-draft-"));
		onTestFinished(() => rm(root, { recursive: true, force: true }));
		const draft = new BuiltDraft(root);
		const tools = { gh: GH, cargo: CARGO, bun: BUN };
		await Promise.all(
			["tools", "release"].map((name) => mkdir(join(root, name))),
		);
		for (const [name, body] of Object.entries(tools)) {
			await writeFile(join(root, "tools", name), `#!/bin/bash\n${body}`);
			await chmod(join(root, "tools", name), 0o755);
		}

		await writeFile(join(root, "is-draft"), "true\n");
		await draft.updateFrom();
		for (const name of packages) await draft.build(name);

		return draft;
	}

	/** Which packages the release's updates come from. */
	async updateFrom(...packages: readonly string[]): Promise<void> {
		await writeFile(
			join(this.root, "packages"),
			packages.map((name) => `${name}\n`).join(""),
		);
	}

	async replace(name: string): Promise<void> {
		await writeFile(join(this.root, "release", name), "not what was built");
	}

	async publish(): Promise<void> {
		await writeFile(join(this.root, "is-draft"), "false\n");
	}

	addFeed(tag: string, { key = KEY }: { readonly key?: string } = {}): boolean {
		const folder = mkdtempSync(join(this.root, "signing-"));

		return (
			this.run(FEED, ["download", tag, folder]).status === 0 &&
			this.run(FEED, ["sign", tag, folder], { UPDATER_KEY: key }).status ===
				0 &&
			this.run(FEED, ["publish", tag, folder]).status === 0
		);
	}

	check() {
		return this.run(PACKAGES, ["check", "v1.2.3"]);
	}

	async files(): Promise<string[]> {
		const files = await readdir(join(this.root, "release"));

		return files.toSorted();
	}

	feed(): Promise<string> {
		return readFile(join(this.root, "release", "latest.json"), "utf8");
	}

	private async build(name: string): Promise<void> {
		const bundle = join(this.root, "bundles", name);
		const hashes = join(this.root, "hashes", `package-hashes-${name}`);
		await mkdir(bundle, { recursive: true });
		await mkdir(hashes, { recursive: true });
		await writeFile(join(bundle, name), `what built ${name}`);
		await writeFile(join(this.root, "release", name), `what built ${name}`);

		const run = this.run(PACKAGES, ["hashes", bundle]);
		await writeFile(join(hashes, "package-hashes.txt"), run.stdout);
	}

	private run(
		script: string,
		args: readonly string[],
		env: NodeJS.ProcessEnv = {},
	) {
		return spawnSync("bash", [script, ...args], {
			encoding: "utf8",
			env: {
				...process.env,
				PATH: `${join(this.root, "tools")}:${process.env.PATH}`,
				ROOT: this.root,
				GITHUB_RUN_ID: "1",
				...env,
			},
		});
	}
}
