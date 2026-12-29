import { git } from "../harness/git.js";
import { setup } from "../harness/index.js";

export function commit(repo: string, subject: string) {
	git(repo, ["commit", "-qm", subject]);
}

/** Insert a path into Git directly because the checkout filesystem may reject its bytes. */
function stagePath(repo: string, name: Buffer, text: string) {
	const blob = git(repo, ["hash-object", "-w", "--stdin"], {
		input: text,
	}).trim();
	git(repo, ["update-index", "-z", "--index-info"], {
		input: Buffer.concat([Buffer.from(`100644 ${blob}\t`), name, Buffer.of(0)]),
	});
}

const raw = Buffer.concat([Buffer.from([0x66, 0xff]), Buffer.from(".md")]);

export function stageRawName(repo: string, text: string) {
	stagePath(repo, raw, text);
}

export async function setupLookalikes() {
	const app = await setup({ repo: { steps: [] } });
	const sibling = Buffer.from("f�.md");
	stagePath(app.repo.path, raw, "original raw line\n");
	stagePath(app.repo.path, sibling, "sibling line\n");
	stagePath(app.repo.path, Buffer.from("f\\xff.md"), "literal byte escapes\n");
	commit(app.repo.path, "both names");
	stagePath(app.repo.path, sibling, "edited sibling\n");
	commit(app.repo.path, "sibling only");
	stagePath(app.repo.path, raw, "edited raw line\n");
	commit(app.repo.path, "raw only");

	await app.repo.open();

	return app;
}
