# mt2mx Test Suite

Comprehensive testing framework for the mt2mx SWIFT MT ↔ ISO 20022 transformation service, including functional validation, scenario testing, and performance benchmarking.

## 📋 Table of Contents

- [Overview](#overview)
- [Test Components](#test-components)
- [Installation](#installation)
- [Quick Start](#quick-start)
- [Functional Testing](#functional-testing)
- [Performance Testing](#performance-testing)
- [Test Scripts Reference](#test-scripts-reference)
- [CI/CD Integration](#cicd-integration)
- [Troubleshooting](#troubleshooting)

## Overview

The mt2mx test suite provides comprehensive testing capabilities across three key areas:

1. **Functional Testing** - Validates message transformations, generation, and validation
2. **Scenario Testing** - Tests real-world transformation scenarios with various message types
3. **Performance Testing** - Measures throughput, latency, and resource utilization to validate vertical scaling improvements

## Test Components

### 🧪 Functional Test Scripts

| Script | Purpose | Key Features |
|--------|---------|--------------|
| `test_scenarios.py` | End-to-end transformation testing | Scenario discovery, generation, validation, transformation |
| `generate_sample.py` | Sample message generation | Support for MT and MX messages with scenarios |
| `validate_sample.py` | Message validation testing | Combined generation and validation workflow |

### 📊 Performance Test Scripts

| Script | Purpose | Key Features |
|--------|---------|--------------|
| `performance_test.py` | Comprehensive performance testing | Load, stress, spike, endurance tests |
| `simple_benchmark.py` | Lightweight asynchronous benchmark | Throughput and latency at selected concurrency levels |
| `detect_leaks.py` | Repeated-request memory analysis | Process RSS trend and optional plot |

## Installation

### Prerequisites

- Python 3.9+
- Rust and Cargo (for running mt2mx)
- Unix-like environment (macOS/Linux)

### Python Dependencies

```bash
# Functional tests and performance suite
python3 -m pip install requests tabulate psutil numpy

# Additional dependencies for the lightweight benchmark
python3 -m pip install aiohttp

# Additional dependencies for memory analysis and plots
python3 -m pip install scipy matplotlib

# Optional for Apache Bench testing
# macOS
brew install ab
# Ubuntu/Debian
apt-get install apache2-utils
```

The transformation scenarios are supplied by an external workflow package; they are not included in this repository. Set the same package path for the server and test tools when running locally:

```bash
export MT2MX_PACKAGE_PATH=/path/to/mt2mx-package-swift-cbpr
```

When API authentication is enabled, configure one credential used by the scripts:

```bash
export MT2MX_API_KEY='your-api-key'
# For JWT mode, use MT2MX_BEARER_TOKEN instead.
```

## Quick Start

### 1. Start mt2mx Server

```bash
# Build and run in release mode for accurate performance testing
cargo build --release
RUST_LOG=info cargo run --release
```

### 2. Run Basic Tests

```bash
# Functional test - generate, validate and transform each matching scenario
python3 test/test_scenarios.py -m MT103

# Generate sample message
python3 test/generate_sample.py MT103 -s standard

# Sequential baseline performance check
python3 test/performance_test.py --baseline
```

## Functional Testing

### test_scenarios.py - Transformation Testing

Runs these three operations for each matching scenario:

1. **Generate sample** - Creates a message from the selected scenario
2. **Validate source** - Validates the generated message
3. **Transform** - Transforms the message

The test does not perform reverse transformation or roundtrip comparison.

#### Usage Examples

```bash
# List all available message types
python3 test/test_scenarios.py --list-types

# Test specific message type
python3 test/test_scenarios.py -m MT103

# Test with specific scenarios
python3 test/test_scenarios.py -m MT103 -s mt103_to_pacs008_cbpr_standard

# Test with multiple samples per scenario
python3 test/test_scenarios.py -m pacs.008 --sample-count 5

# Enable debug output
python3 test/test_scenarios.py -m MT202 --debug

# Export results to JSON
python3 test/test_scenarios.py -m camt.054 --export

# Override a container-specific package path from mt2mx.config.json
python3 test/test_scenarios.py --package-path /path/to/mt2mx-package-swift-cbpr -m MT103
```

#### Command-line Options

| Option | Short | Description |
|--------|-------|-------------|
| `--message-type` | `-m` | Message type to test (e.g., MT103, pacs.008) |
| `--scenario` | `-s` | Specific scenario(s) to test |
| `--sample-count` | `-c` | Number of samples per scenario (default: 1) |
| `--debug` | `-d` | Enable debug output |
| `--export` | `-e` | Export results to JSON file |
| `--base-url` | `-u` | Base URL of service (default: http://localhost:3000) |
| `--list-types` | `-l` | List all available message types |
| `--list-scenarios` | | List scenarios for a message type |
| `--config` | | Configuration file (default: repository `mt2mx.config.json`) |
| `--package-path` | | Scenario package directory; overrides config and `MT2MX_PACKAGE_PATH` |

### generate_sample.py - Sample Generation

Generates sample SWIFT MT or ISO 20022 messages using the mt2mx API.

#### Usage Examples

```bash
# List package scenario IDs, then pass one to the generator
python3 test/test_scenarios.py --list-scenarios -m MT103
python3 test/generate_sample.py MT103 -s standard

# Generate pacs.008 with pretty XML formatting
python3 test/generate_sample.py pacs.008 -s high_value -p

# Save generated message to file
python3 test/generate_sample.py camt.052 -s interim_report -o sample.xml

# Generate with debug output
python3 test/generate_sample.py MT202 -s correspondent -d
```

#### Command-line Options

| Option | Short | Description |
|--------|-------|-------------|
| `message_type` | | Message type to generate (positional) |
| `--scenario` | `-s` | Scenario to use for generation |
| `--host` | `-H` | API host URL (default: http://localhost:3000) |
| `--debug` | `-d` | Enable debug output |
| `--validation` | `-v` | Deprecated; validation is controlled by the package workflow |
| `--output` | `-o` | Output file (default: stdout) |
| `--pretty` | `-p` | Pretty print XML output |

### validate_sample.py - Validation Testing

Combines generation and validation in a single workflow.

#### Usage Examples

```bash
# Generate and validate MT101
python3 test/validate_sample.py MT101 -s single_payment

# Validate with business rules
python3 test/validate_sample.py pacs.008 -s cbpr_standard

# Verbose mode with generated message display
python3 test/validate_sample.py MT103 -s standard -v

# Full validation with all options
python3 test/validate_sample.py camt.052 -s cbpr -v
```

#### Command-line Options

| Option | Short | Description |
|--------|-------|-------------|
| `message_type` | | Message type to validate (positional) |
| `--scenario` | `-s` | Scenario to use |
| `--host` | `-H` | API host URL |
| `--debug` | `-d` | Enable debug output |
| `--json` | `-j` | Output raw JSON response |
| `--verbose` | `-v` | Show generated message |

## Performance Testing

### performance_test.py - Comprehensive Performance Testing

Performance tests measure throughput, latency, request failures and process resources. Compare runs made with the same host, package, build mode and request profile; the suite does not enforce universal thresholds.

#### Key Metrics Measured

- **Throughput**: Requests per second (RPS)
- **Latency**: P50, P95, P99 percentiles
- **CPU Usage**: mt2mx process CPU utilization
- **Memory Usage**: RSS (Resident Set Size)
- **Thread Count**: Number of active threads
- **Error Rates**: Failed request percentage

#### Test Types

##### 1. Baseline Test
Single-threaded sequential test to establish baseline performance.

```bash
python3 test/performance_test.py --baseline
```

##### 2. Load Test
Fixed load with configurable concurrency.

```bash
# 100 concurrent connections, 1000 total requests
python3 test/performance_test.py --test load -c 100 -n 1000
```

##### 3. Stress Test
Gradually increasing load to find breaking point.

```bash
# Increase from 20 to 200 connections in steps
python3 test/performance_test.py --test stress --max-concurrency 200
```

##### 4. Spike Test
Sudden burst of traffic to test resilience.

```bash
# 500 concurrent connections for 10 seconds
python3 test/performance_test.py --test spike -c 500
```

##### 5. Endurance Test
Sustained load over extended period.

```bash
# 50 concurrent connections for 5 minutes
python3 test/performance_test.py --test endurance -c 50 --duration 5
```

##### 6. Apache Bench Integration
Industry-standard HTTP benchmarking.

```bash
# Requires ab installation
python3 test/performance_test.py --test ab -c 100 -n 10000
```

#### Command-line Options

| Option | Description | Default |
|--------|-------------|---------|
| `--url` | Base URL of mt2mx service | http://localhost:3000 |
| `--test` | Test type: baseline, load, stress, spike, endurance, ab, all | - |
| `--baseline` | Run baseline test and save results | - |
| `-c, --concurrency` | Number of concurrent connections | 10 |
| `-n, --requests` | Total number of requests | 1000 |
| `--max-concurrency` | Maximum concurrency for stress test | 200 |
| `--duration` | Duration in minutes for endurance test | 5 |
| `--save` | Save results to JSON file | - |
| `--compare` | Compare two result files | - |
| `--html-report` | Generate HTML report with charts | - |
| `--debug` | Enable debug output | - |

#### Performance Comparison

```bash
# Compare baseline vs optimized results
python3 test/performance_test.py --compare baseline.json optimized.json

# Generate visual HTML report
python3 test/performance_test.py --test stress --html-report
```

#### Lightweight Benchmark and Memory Analysis

```bash
python3 test/simple_benchmark.py
python3 test/detect_leaks.py --samples 50 --requests-per-sample 20
```

Set `MT2MX_URL` to change the server URL for `simple_benchmark.py`. The memory analysis script requires `psutil`, `numpy`, `scipy`, and `matplotlib`; use `--plot` to save a chart.

### Interpreting Results

Treat the output as measurements rather than pass/fail performance targets. Compare runs using the same message package, machine, build mode and request profile.

## Test Result Formats

### Functional Test Results

```
+--------------+----------+--------+-----------+-----------+-----------+--------+
| Message Type | Scenario | Sample | Generator | Validator | Transform | Errors |
+==============+==========+========+===========+===========+===========+========+
| MT103        | standard | 1      | ✅        | ✅        | ✅        |        |
+--------------+----------+--------+-----------+-----------+-----------+--------+
```

### Performance Test Results

```
============================================================
Performance Test Results: Load Test (c=50)
============================================================
| Metric                 | Value         |
|========================|===============|
| Throughput             | 17.96 req/s   |
| Latency P99            | 1526.52 ms    |
| mt2mx CPU Usage      | 13.5%         |
| mt2mx Memory (RSS)   | 705.33 MB     |
| mt2mx Threads        | 16            |
| Concurrent Connections | 50            |
```

### JSON Export Format

```json
{
  "test_name": "Load Test (c=50)",
  "timestamp": "2025-08-30T17:30:00",
  "duration_seconds": 28.15,
  "total_requests": 200,
  "successful_requests": 200,
  "throughput_rps": 7.10,
  "latency_p99_ms": 7766.74,
  "cpu_usage_percent": 13.5,
  "memory_usage_mb": 705.33,
  "error_rate_percent": 0.0
}
```

## CI/CD Integration

### GitHub Actions

The [CI/CD workflow](../.github/workflows/ci-cd.yml) runs on pushes, pull requests and manual dispatch. It runs Rust unit tests, Python test-tool unit tests and MT103 functional scenarios against the Docker Compose services. The functional test uses version `2.1.4` of the external workflow package, requires every generation, validation and transformation to succeed, and uploads its JSON results as an artifact. Service logs are displayed when the job fails.

A push of a `v*` tag also publishes the Docker image to `ghcr.io/<owner>/<repository>` after all tests pass, using the tag and `latest`. Publishing uses GitHub's `GITHUB_TOKEN` with package write permission; repository or organization Actions settings must permit package publication. Package visibility is managed in GitHub Packages. Performance benchmarks remain manual because their results depend on the execution environment.

When changing the package version, update both the Compose build argument and the package references in the CI/CD workflow. The functional tests use the authentication settings in the checked-in configuration; configure credentials in the workflow if authentication is enabled.

### Exit Codes

- **0**: Success (tests passed)
- **1**: Failure (tests failed or criteria not met)

## Directory Structure

```
test/
├── README.md                    # This file
├── test_scenarios.py            # Functional transformation testing
├── generate_sample.py           # Sample message generator
├── validate_sample.py           # Validation testing
├── performance_test.py          # Performance testing framework
├── simple_benchmark.py          # Lightweight asynchronous benchmark
├── detect_leaks.py              # Memory growth analysis
├── api_client.py                # Shared authentication headers
├── test_suite_tests.py          # Unit tests for local scenario discovery
└── logs/                        # Functional test logs and exports
    └── test_results_*.json      # Timestamped test results
```

## Troubleshooting

### Common Issues

#### 1. Module Import Errors
```bash
# Install required Python packages
python3 -m pip install requests tabulate

# Optional for enhanced monitoring
pip3 install psutil numpy
```

#### 2. Connection Refused
- Verify mt2mx is running: `curl http://localhost:3000/health`
- Check correct port: `lsof -i :3000`
- Use `--url` flag for different server location

#### 3. No Scenarios Found
- The external workflow package is not included in this repository.
- Check that the selected package contains `scenarios/index.json`.
- Set `MT2MX_PACKAGE_PATH` or pass `--package-path` to `test_scenarios.py`.
- Ensure the server is using the same package path.

#### 4. Authentication Failed
- Set `MT2MX_API_KEY` when the service uses API-key authentication.
- Set `MT2MX_BEARER_TOKEN` when the service uses JWT authentication.
- Configure only one credential variable at a time.

#### 5. Low Performance Metrics
- Ensure using release build: `cargo build --release`
- Check system resources: `top` or `htop`
- Verify no other processes consuming CPU

#### 6. CPU/Memory Showing 0
- Install psutil for accurate metrics: `pip3 install psutil`
- Script has fallback methods but psutil is recommended

#### 7. Apache Bench Not Found
```bash
# macOS
brew install ab

# Ubuntu/Debian
apt-get install apache2-utils
```

### Debug Mode

Enable debug output for detailed troubleshooting:

```bash
# Functional tests
python3 test/test_scenarios.py -m MT103 --debug

# Performance tests
python3 test/performance_test.py --test load --debug
```

### Performance Monitoring

Monitor mt2mx during tests:

```bash
# Watch process stats
watch -n 1 'ps aux | grep -E "(cargo|mt2mx)" | grep -v grep'

# Monitor port connections
watch -n 1 'netstat -an | grep :3000 | grep ESTABLISHED | wc -l'

# System resources
top -o cpu  # macOS
htop        # Linux
```

## Best Practices

1. **Always use release builds** for performance testing
2. **Run baseline tests** before making changes
3. **Save test results** for comparison and tracking
4. **Monitor system resources** during tests
5. **Use appropriate test types** for different scenarios
6. **Export results** for CI/CD and reporting

## Contributing

When adding new tests:

1. Follow existing naming conventions
2. Add documentation to this README
3. Include appropriate error handling
4. Support both debug and normal modes
5. Provide example usage
6. Update CI/CD configurations if needed

## Support

For issues or questions:
- Check the [Troubleshooting](#troubleshooting) section
- Review debug output with `--debug` flag
- Check mt2mx logs with `RUST_LOG=debug`
- Report issues at https://github.com/anthropics/mt2mx/issues