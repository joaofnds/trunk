import re
import unittest

from repository_sources import ROOT

WORKFLOWS = {path.name: path.read_text() for path in sorted((ROOT / '.github' / 'workflows').glob('*.yml'))}
CI = WORKFLOWS['ci.yml']
LAST_JOB = 'passed'


def jobs(workflow):
    """The text of each job, by its id."""
    _, _, body = workflow.partition('\njobs:\n')
    _, *parts = re.split(r'^  ([\w-]+):$', body, flags=re.MULTILINE)

    return dict(zip(parts[::2], parts[1::2]))


def waited_for(job):
    needs = re.search(r'^    needs: \[([^\]]*)\]$', job, re.MULTILINE).group(1)

    return set(re.split(r',\s*', needs.strip(' \n,')))


def recipes_ci_runs():
    """The recipes CI runs, a coverage run counted as the test run it is."""
    return {recipe.removesuffix('-cov') for recipe in re.findall(r'^ *(?:- )?run: just ([\w-]+)$', CI, re.MULTILINE)}


def recipes_of_check():
    return set(re.search(r'^check: (.+)$', (ROOT / 'justfile').read_text(), re.MULTILINE).group(1).split())


class Workflows(unittest.TestCase):
    def test_ci_runs_every_recipe_of_just_check(self):
        self.assertEqual(recipes_of_check() - recipes_ci_runs(), set(),
                         'nothing but CI checks a pushed commit, so a recipe with no job here is a check nobody runs')

    def test_what_only_ci_runs_is_named(self):
        self.assertEqual(recipes_ci_runs() - recipes_of_check(),
                         {'app-test-file-events', 'bench-check', 'cargo-test-file-events'},
                         'a check that passes here and fails only after the push needs a reason to stay out of '
                         '`just check`, and the justfile gives these theirs')

    def test_the_last_job_of_ci_waits_for_every_other(self):
        ci = jobs(CI)

        self.assertEqual(waited_for(ci[LAST_JOB]), ci.keys() - {LAST_JOB},
                         'the branch rule asks for this job alone, so one it leaves out can be red on a merge')

    def test_a_release_publishes_after_its_tests_and_its_advisory_scan(self):
        release = jobs(WORKFLOWS['release.yml'])

        self.assertLessEqual({'ci-passed', 'advisories'}, waited_for(release['publish']),
                             'a check the publish does not wait for keeps nothing from a user')

    def test_every_job_has_a_time_limit(self):
        limit = r'timeout-minutes: \d+'
        one_of_these_workflows = rf'uses: \./\.github/workflows/(?:{"|".join(WORKFLOWS)})'
        unlimited = [f'{name}: {job}' for name, workflow in WORKFLOWS.items() for job, text in jobs(workflow).items()
                     if not re.search(rf'^    (?:{limit}|{one_of_these_workflows})$', text, re.MULTILINE)]

        self.assertEqual(unlimited, [], 'GitHub ends a hung job after six hours, and the release waits for it')

    def test_no_workflow_gives_every_job_a_token_that_writes(self):
        defaults = {name: re.search(r'^permissions:\n((?:  .+\n)+)', workflow, re.MULTILINE)
                    for name, workflow in WORKFLOWS.items()}

        self.assertEqual({name: found and found.group(1) for name, found in defaults.items()},
                         dict.fromkeys(WORKFLOWS, '  contents: read\n'),
                         'a job that runs the build scripts of dependencies would hold it too')


if __name__ == '__main__':
    unittest.main()
