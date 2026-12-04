export const CODE_TEMPLATES: Record<string, string> = {
  cpp: `#include <bits/stdc++.h>
using namespace std;

int main() {
    ios::sync_with_stdio(false);
    cin.tie(nullptr);
    
    return 0;
}
`,
  c: `#include <stdio.h>

int main(void) {
    
    return 0;
}
`,
  java: `import java.util.*;

public class Main {
    public static void main(String[] args) {
        Scanner sc = new Scanner(System.in);
        
    }
}
`,
  python: `import sys

def solve():
    pass

if __name__ == "__main__":
    solve()
`,
  go: `package main

import "fmt"

func main() {
\tvar a, b int
\tfmt.Scan(&a, &b)
\tfmt.Println(a + b)
}
`,
  rust: `use std::io::{self, Read};

fn main() {
    let mut input = String::new();
    io::stdin().read_to_string(&mut input).unwrap();
    let mut iter = input.split_whitespace();
    
}
`,
}
