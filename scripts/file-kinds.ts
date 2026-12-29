/** Written by `just command-types`, one line for each command. */
const GENERATED = "src/lib/command-replies.ts";
const RUST_TEST_CODE =
	/(?:^|\/)(?:tests|benches|examples|fixtures)\/|(?:^|\/)(?:(?:\w+_)?tests|test_\w+)\.rs$/;

export function isTestCode(path: string): boolean {
	return /^(?:(?:src|scripts)\/.*\.test\.ts$|src\/.*__tests__\/.*\.ts$|tests\/.*\.ts$)/.test(
		path,
	);
}

export function isSource(path: string): boolean {
	return /\.(?:rs|ts|js|mjs|svelte|css)$/.test(path);
}

/** Whether a file is code the app or its tooling runs, and not a test's. A test
 *  file grows with the cases of one subject, so its length says nothing. */
export function isShippedCode(path: string): boolean {
	return (
		/^(?:src|src-tauri|scripts)\/.*\.(?:rs|ts|svelte)$/.test(path) &&
		path !== GENERATED &&
		!isTestCode(path) &&
		!RUST_TEST_CODE.test(path)
	);
}
