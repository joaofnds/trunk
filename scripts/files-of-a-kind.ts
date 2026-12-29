const KIND =
	/(?:^|\/)(?:(?:\w+[-_])*(?:helpers?|utils?)|common|constants?|enums?|interfaces?|misc|shared|types?)\.(?:rs|ts)$/;

/** The files a test's repository is built from, which are nobody's code. */
const CONTENT = "src-tauri/fixtures/content/";

export function filesOfAKind(paths: readonly string[]): string[] {
	return paths.filter((path) => KIND.test(path) && !path.startsWith(CONTENT));
}
