#!/bin/sh
# Installs what the shipped program needs to answer the cases and to replay an order of events: the
# cargo-nextest that runs a project's tests, the cargo-llvm-cov and the llvm-tools that say which
# lines they ran, the cargo-semver-checks that compares a library with main's, the betterleaks that
# looks for secrets, and the tla2tools.jar that a project with a model pins.
# The programs go in the folder given, or beside cargo: the proofs run in a later shell of the same
# step, whose search path no step can add to.
set -eu
to=${1:-$(dirname "$(command -v cargo)")}
folder=$(mktemp -d)
trap 'rm -rf "$folder"' EXIT

nextest=0.9.136
llvm_cov=0.8.7
semver_checks=0.52.0
betterleaks=2.0.3
tla2tools=1.7.4
tla2tools_sha256=936a262061c914694dfd669a543be24573c45d5aa0ff20a8b96b23d01e050e88
case $(uname -sm) in
"Linux x86_64")
	nextest_target=x86_64-unknown-linux-gnu
	nextest_sha256=a098eed56f2dd88c7fdca1e554a6b99fa1ffbd2a7a1c41b865700112981f6f52
	llvm_cov_target=x86_64-unknown-linux-gnu
	llvm_cov_sha256=9a75fe29538d3800b3da57f6f6efb64cba5c720a257bf0cb8b51f39d495a9168
	semver_checks_target=x86_64-unknown-linux-gnu
	semver_checks_sha256=3240d156a489369b42e17dddced9cb4bb3e976dc4a84ab1d93e46e47115e0e4b
	betterleaks_target=linux_x64
	betterleaks_sha256=08300905d9c526a19712779ba05084a734ed9fdcc633da72a8ec4a708a6ba2ac
	;;
"Darwin arm64")
	nextest_target=universal-apple-darwin
	nextest_sha256=905fa8b5150caa012b182f6e1b9234c62aed8290883f848e7416f974faada4ce
	llvm_cov_target=aarch64-apple-darwin
	llvm_cov_sha256=3efee732ed7e9a653e20d96c930e0ec799901289cce90f46bb20f627e2c0d2e9
	semver_checks_target=aarch64-apple-darwin
	semver_checks_sha256=5fcfc7bdf38a7c123c0b423d94300814aefd4169cac330423bebcb5383fe8548
	betterleaks_target=darwin_arm64
	betterleaks_sha256=66b4ee570aeb0a8183503c89f39c5f619a526756ddc07ceaf67e7903754b7fce
	;;
*)
	nextest_target='' nextest_sha256='' llvm_cov_target='' llvm_cov_sha256=''
	semver_checks_target='' semver_checks_sha256='' betterleaks_target='' betterleaks_sha256=''
	;;
esac

# fetch <program> <address of its archive> <sha256>
fetch() {
	if command -v "$1" >/dev/null; then
		return
	fi
	if [ -z "$3" ]; then
		echo "there is no $1 here, and no checksum of one for $(uname -sm)"
		exit 1
	fi
	curl -fsSL --retry 2 -o "$folder/$1.tar.gz" "$2"
	echo "$3  $folder/$1.tar.gz" | shasum -a 256 -c -
	tar -xzf "$folder/$1.tar.gz" -C "$to" "$1"
}

host=https://github.com
fetch cargo-nextest \
	"$host/nextest-rs/nextest/releases/download/cargo-nextest-$nextest/cargo-nextest-$nextest-$nextest_target.tar.gz" \
	"$nextest_sha256"
fetch cargo-llvm-cov \
	"$host/taiki-e/cargo-llvm-cov/releases/download/v$llvm_cov/cargo-llvm-cov-$llvm_cov_target.tar.gz" \
	"$llvm_cov_sha256"
fetch cargo-semver-checks \
	"$host/obi1kenobi/cargo-semver-checks/releases/download/v$semver_checks/cargo-semver-checks-$semver_checks_target.tar.gz" \
	"$semver_checks_sha256"
fetch betterleaks \
	"$host/betterleaks/betterleaks/releases/download/v$betterleaks/betterleaks_${betterleaks}_$betterleaks_target.tar.gz" \
	"$betterleaks_sha256"

# Java opens this one, so it is no program that the shell could find.
if [ ! -f "$to/tla2tools.jar" ]; then
	curl -fsSL --retry 2 -o "$folder/tla2tools.jar" \
		"$host/tlaplus/tlaplus/releases/download/v$tla2tools/tla2tools.jar"
	echo "$tla2tools_sha256  $folder/tla2tools.jar" | shasum -a 256 -c -
	mv "$folder/tla2tools.jar" "$to/"
fi

# rustup installs dod's own Rust at the first call that needs it. The proof check runs the rules side by
# side, and two such installs at once break each other.
rustup toolchain install --no-self-update

# The samples run whichever Rust a project with no toolchain file gets here, and not dod's own.
cd "$folder"
rustup component add llvm-tools
