import type { RepositoryReadHost } from "./repository-read-host.js";

export const perfLinesWritten = (host: RepositoryReadHost) =>
	host
		.sent("perf_append")
		.map(({ lines }) => (lines as string[]).map((line) => JSON.parse(line)));
