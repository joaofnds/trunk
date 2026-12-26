import { type LayoutExport, loadExport, mountGraph } from "../graph-render.js";

export function withFirstRefNamed(
	fixture: LayoutExport,
	name: string,
): LayoutExport {
	const first = fixture.layout.commits.flatMap((commit) => commit.refs).at(0);
	const commits = fixture.layout.commits.map((commit) => ({
		...commit,
		refs: commit.refs.map((ref) =>
			ref === first ? { ...ref, short_name: name } : ref,
		),
	}));

	return { ...fixture, layout: { ...fixture.layout, commits } };
}

export const mountAllFourShapes = () =>
	mountGraph(loadExport("stash-14-merge-tip"), 1);
