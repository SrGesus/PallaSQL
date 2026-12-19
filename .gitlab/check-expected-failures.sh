#!/bin/sh
# Accepts a failed test run on the upstream task branches, where tests are
# expected to fail until the stubs are implemented. The run is accepted if
# every failed test either panicked at a `todo!()` or is listed in
# .gitlab/expected-failures. Everywhere else (solution branches, forks) a
# failed test run stays failed.
#
# Set CHECK_EXPECTED_FAILURES=1 to run the check locally.
set -eu

junit=target/nextest/ci/junit.xml
expected=.gitlab/expected-failures

case "${CI_PROJECT_PATH:-}:${CI_COMMIT_BRANCH:-}" in
    imlab/tasks.rs:*-solution) exit 1 ;;
    imlab/tasks.rs:?*) ;;
    *) [ "${CHECK_EXPECTED_FAILURES:-}" = 1 ] || exit 1 ;;
esac

if [ ! -f "$junit" ]; then
    echo "error: $junit not found, the tests did not run" >&2
    exit 1
fi

# Prints "todo <test>" or "fail <test>" for each failed test.
failures=$(awk '
    function attr(s, a,    i, r) {
        i = index(s, " " a "=\"")
        if (!i) return ""
        r = substr(s, i + length(a) + 3)
        return substr(r, 1, index(r, "\"") - 1)
    }
    /<testcase / { id = attr($0, "classname") " " attr($0, "name") }
    /<(failure|error)[ >\/]/ { infail = 1; todo = 0 }
    infail && /not yet implemented/ { todo = 1 }
    infail && /(<\/(failure|error)>|<(failure|error)[^>]*\/>)/ {
        print (todo ? "todo" : "fail") " " id
        infail = 0
    }
' "$junit")

listed=$( [ -f "$expected" ] && grep -v -e '^#' -e '^[[:space:]]*$' "$expected" || true)

# Failed tests that are neither todo!() nor listed.
unexpected=$(echo "$failures" | sed -n 's/^fail //p' | grep -vxF -e "$listed" -e '' || true)

echo "$failures" | while read -r kind test; do
    [ -n "$kind" ] || continue
    if [ "$kind" = todo ]; then
        echo "expected (todo!): $test"
    elif printf '%s\n' "$unexpected" | grep -qxF "$test"; then
        echo "UNEXPECTED:       $test"
    else
        echo "expected (listed): $test"
    fi
done

printf '%s\n' "$listed" | while read -r test; do
    [ -n "$test" ] || continue
    echo "$failures" | cut -d' ' -f2- | grep -qxF "$test" ||
        echo "warning: listed in $expected but did not fail: $test"
done

if [ -n "$unexpected" ]; then
    echo "error: tests failed that are neither todo!() stubs nor listed in $expected" >&2
    exit 1
fi
echo "all test failures are expected"
