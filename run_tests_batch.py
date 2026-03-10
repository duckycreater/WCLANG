import os
import subprocess
import glob

def run_tests():
    tests = glob.glob("tests/*.wc")
    passed = []
    failed = []
    
    print(f"Found {len(tests)} tests.")
    
    for test in tests:
        print(f"Running {test}...", end='', flush=True)
        result = subprocess.run(["python", "src/wclang.py", "check", test], capture_output=True, text=True)
        if result.returncode == 0:
            print(" PASS")
            passed.append(test)
        else:
            print(" FAIL")
            # Heuristic: If filename contains 'fail' or 'error' or 'invalid', it implies expected failure.
            # But returncode 0 means success. So fail means compiler rejected it.
            # If expected fail, then FAIL result is actually GOOD.
            failed.append((test, result.stderr))

    print("\nSummary:")
    print(f"Passed (Compiler Accepted): {len(passed)}")
    print(f"Failed (Compiler Rejected): {len(failed)}")
    
    print("\nRejected Tests:")
    for t, err in failed:
        print(f"{t}")
        # print(err[:200]) # truncated error

if __name__ == "__main__":
    run_tests()
