#!/usr/bin/env bash

set -Eeuo pipefail

# Configuration
PROPERTIES_FILE="gradle/wrapper/gradle-wrapper.properties"
GRADLE_PROPERTIES_FILE="gradle.properties"
SDKMAN_DIR="${SDKMAN_DIR:-$HOME/.sdkman}"


# Utility functions
error() {
    echo "ERROR: $*" >&2
    exit 1
}

info() {
    echo ""
    echo "==> $*"
}


# Check dependencies
for cmd in curl unzip sed grep sort find; do
    command -v "$cmd" >/dev/null 2>&1 ||
        error "Required command not found: $cmd"
done

[[ -f "$PROPERTIES_FILE" ]] ||
    error "Gradle wrapper properties file not found: $PROPERTIES_FILE"


# Detect Gradle distribution
DISTRIBUTION_URL=$(
    sed -n 's/^[[:space:]]*distributionUrl[[:space:]]*=[[:space:]]*//p' \
        "$PROPERTIES_FILE" |
    head -n 1 |
    sed 's/\\:/:/g'
)

[[ -n "$DISTRIBUTION_URL" ]] ||
    error "distributionUrl not found in $PROPERTIES_FILE"

if [[ "$DISTRIBUTION_URL" =~ gradle-([0-9]+\.[0-9]+(\.[0-9]+)?)-bin\.zip ]]; then
    GRADLE_VERSION="${BASH_REMATCH[1]}"
else
    error "Unable to determine Gradle version from distributionUrl"
fi

info "Detected Gradle distribution: $GRADLE_VERSION"
echo "URL: $DISTRIBUTION_URL"


# Locate Java 17
JAVA17_HOME="${JAVA17_HOME:-}"

# Use JAVA_HOME if it already points to Java 17.
if [[ -z "$JAVA17_HOME" && -n "${JAVA_HOME:-}" ]]; then
    if [[ -x "$JAVA_HOME/bin/java" ]] &&
       "$JAVA_HOME/bin/java" -version 2>&1 | grep -qE '"17([.]|")'; then
        JAVA17_HOME="$JAVA_HOME"
    fi
fi

# Otherwise, detect Java 17 installed through SDKMAN.
if [[ -z "$JAVA17_HOME" ]]; then
    JAVA_CANDIDATES_DIR="$SDKMAN_DIR/candidates/java"

    if [[ -d "$JAVA_CANDIDATES_DIR" ]]; then
        mapfile -t JAVA17_CANDIDATES < <(
            find "$JAVA_CANDIDATES_DIR" \
                -mindepth 1 -maxdepth 1 -type d -name '17*' \
                -printf '%p\n' |
            sort -V
        )

        if (( ${#JAVA17_CANDIDATES[@]} > 0 )); then
            JAVA17_HOME="${JAVA17_CANDIDATES[-1]}"
        fi
    fi
fi

[[ -n "$JAVA17_HOME" && -x "$JAVA17_HOME/bin/java" ]] ||
    error "Java 17 not found. Install Java 17 or set JAVA17_HOME."

JAVA17_HOME="$(cd "$JAVA17_HOME" && pwd -P)"

JAVA_VERSION_OUTPUT=$("$JAVA17_HOME/bin/java" -version 2>&1)

if ! grep -qE '"17([.]|")' <<< "$JAVA_VERSION_OUTPUT"; then
    error "JAVA17_HOME does not point to a Java 17 installation."
fi

info "Java 17 detected"
echo "JAVA_HOME: $JAVA17_HOME"
"$JAVA17_HOME/bin/java" -version


# Configure Java 17 for this project only

info "Configuring Gradle JVM"

# Preserve existing properties while updating org.gradle.java.home.
TEMP_PROPERTIES=$(mktemp)

if [[ -f "$GRADLE_PROPERTIES_FILE" ]]; then
    awk -v java_home="$JAVA17_HOME" '
        BEGIN { updated = 0 }
        /^org\.gradle\.java\.home[[:space:]]*=/ {
            if (!updated) {
                print "org.gradle.java.home=" java_home
                updated = 1
            }
            next
        }
        { print }
        END {
            if (!updated)
                print "org.gradle.java.home=" java_home
        }
    ' "$GRADLE_PROPERTIES_FILE" > "$TEMP_PROPERTIES"
else
    echo "org.gradle.java.home=$JAVA17_HOME" > "$TEMP_PROPERTIES"
fi

mv "$TEMP_PROPERTIES" "$GRADLE_PROPERTIES_FILE"

echo "Gradle JVM configured in $GRADLE_PROPERTIES_FILE"

# Ensure the current Gradle process also uses Java 17.
export JAVA_HOME="$JAVA17_HOME"
export PATH="$JAVA_HOME/bin:$PATH"


# Download Gradle distribution

TMP_DIR=$(mktemp -d)
trap 'rm -rf "$TMP_DIR"' EXIT

info "Downloading Gradle $GRADLE_VERSION"

if ! curl -fL --retry 3 "$DISTRIBUTION_URL" \
    -o "$TMP_DIR/gradle.zip"; then
    error "Failed to download Gradle distribution."
fi


# Extract Gradle distribution

info "Extracting Gradle"

unzip -q "$TMP_DIR/gradle.zip" -d "$TMP_DIR"

GRADLE_BIN="$TMP_DIR/gradle-$GRADLE_VERSION/bin/gradle"

[[ -x "$GRADLE_BIN" ]] ||
    error "Gradle executable not found: $GRADLE_BIN"


# Generate Gradle Wrapper

info "Generating Gradle Wrapper"

"$GRADLE_BIN" --no-daemon wrapper \
    --gradle-version "$GRADLE_VERSION" \
    --distribution-type bin


# Verify installation

[[ -f "./gradlew" ]] ||
    error "Gradle Wrapper generation failed: gradlew not found."

chmod +x ./gradlew

info "Verifying Gradle Wrapper"

./gradlew --version


# Installation completed

info "Gradle Wrapper successfully installed"

echo "Gradle version: $GRADLE_VERSION"
echo "Java version: 17"
echo "Java home: $JAVA17_HOME"
echo "Project configuration: $GRADLE_PROPERTIES_FILE"

echo ""
echo "You can now build your project using:"
echo "  ./gradlew clean build"
