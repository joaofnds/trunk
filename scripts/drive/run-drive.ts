import { execFile } from "node:child_process";

interface Ended {
	readonly code: number | string | null | undefined;
	readonly stderr: string;
}

export function runDrive(
	dir: string,
	...words: readonly string[]
): Promise<Ended> {
	return new Promise((ended) => {
		execFile(
			"bun",
			["scripts/drive/drive.ts", ...words],
			{ env: { ...process.env, TRUNK_DRIVE_DIR: dir } },
			(error, _stdout, stderr) => ended({ code: error?.code, stderr }),
		);
	});
}
