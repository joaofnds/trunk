/** This process's environment with none of the developer's git configuration or editor
 *  in it, for a git or a host a test starts. The variables stop git. libgit2 ignores
 *  them and reads the folder `XDG_CONFIG_HOME` names, so that goes, and it reads the
 *  home too, so a host is also given one of its own. `scripts/cargo-runner.sh` does the
 *  same for the Rust tests. */
export function withoutDevelopersGit(): NodeJS.ProcessEnv {
	const env: NodeJS.ProcessEnv = {
		...process.env,
		GIT_CONFIG_GLOBAL: "/dev/null",
		GIT_CONFIG_NOSYSTEM: "1",
	};
	delete env.XDG_CONFIG_HOME;
	delete env.GIT_EDITOR;
	delete env.EDITOR;
	delete env.VISUAL;

	return env;
}
