#!/usr/bin/env python3
"""
Upload rdfind output to Rdfind Duplicate Planner and get a shareable session link.

Usage:
    python upload.py results.txt
    python upload.py -f results.txt --server http://myserver:8080
    python upload.py --help
"""

import argparse
import json
import sys
from pathlib import Path
from urllib.request import Request, urlopen
from urllib.error import URLError, HTTPError
from urllib.parse import urljoin


def upload_file(file_path: Path, server_url: str, filename: str = None) -> dict:
    """
    Upload an rdfind output file to the server.
    
    Args:
        file_path: Path to the rdfind output file
        server_url: Base URL of the server
        filename: Optional custom filename to use
        
    Returns:
        dict with session_id, url, groups, total_files, wasted_space
    """
    # Read file content
    content = file_path.read_text(encoding='utf-8')
    
    # Prepare JSON payload
    payload = {
        "content": content,
        "filename": filename or file_path.name
    }
    
    # Build request
    url = urljoin(server_url.rstrip('/') + '/', 'api/upload')
    data = json.dumps(payload).encode('utf-8')
    
    request = Request(
        url,
        data=data,
        headers={
            'Content-Type': 'application/json',
            'Accept': 'application/json'
        },
        method='POST'
    )
    
    try:
        with urlopen(request, timeout=30) as response:
            return json.loads(response.read().decode('utf-8'))
    except HTTPError as e:
        error_body = e.read().decode('utf-8')
        try:
            error_data = json.loads(error_body)
            raise RuntimeError(f"Server error: {error_data.get('error', error_body)}")
        except json.JSONDecodeError:
            raise RuntimeError(f"Server error ({e.code}): {error_body}")
    except URLError as e:
        raise RuntimeError(f"Connection error: {e.reason}")


def format_size(bytes_size: int) -> str:
    """Format bytes as human-readable size."""
    for unit in ['B', 'KB', 'MB', 'GB', 'TB']:
        if bytes_size < 1024:
            return f"{bytes_size:.2f} {unit}"
        bytes_size /= 1024
    return f"{bytes_size:.2f} PB"


def main():
    parser = argparse.ArgumentParser(
        description='Upload rdfind output to Rdfind Duplicate Planner',
        formatter_class=argparse.RawDescriptionHelpFormatter,
        epilog="""
Examples:
  %(prog)s results.txt
  %(prog)s -f results.txt --server http://localhost:8080
  %(prog)s results.txt -o json
  
The script will output a shareable URL that opens the planner
with your duplicate file data pre-loaded.
"""
    )
    
    parser.add_argument(
        'file',
        nargs='?',
        type=Path,
        help='Path to rdfind output file'
    )
    
    parser.add_argument(
        '-f', '--file',
        dest='file_flag',
        type=Path,
        help='Path to rdfind output file (alternative to positional argument)'
    )
    
    parser.add_argument(
        '-s', '--server',
        default='http://localhost:8080',
        help='Server URL (default: http://localhost:8080)'
    )
    
    parser.add_argument(
        '-n', '--name',
        help='Custom filename to use (default: original filename)'
    )
    
    parser.add_argument(
        '-o', '--output',
        choices=['url', 'json', 'human'],
        default='human',
        help='Output format (default: human)'
    )
    
    parser.add_argument(
        '-q', '--quiet',
        action='store_true',
        help='Only output the URL (same as -o url)'
    )
    
    args = parser.parse_args()
    
    # Determine file path
    file_path = args.file_flag or args.file
    if not file_path:
        parser.error("Please provide a file path")
    
    if not file_path.exists():
        print(f"Error: File not found: {file_path}", file=sys.stderr)
        sys.exit(1)
    
    if not file_path.is_file():
        print(f"Error: Not a file: {file_path}", file=sys.stderr)
        sys.exit(1)
    
    # Upload
    try:
        result = upload_file(file_path, args.server, args.name)
    except RuntimeError as e:
        print(f"Error: {e}", file=sys.stderr)
        sys.exit(1)
    except Exception as e:
        print(f"Unexpected error: {e}", file=sys.stderr)
        sys.exit(1)
    
    # Build full URL
    full_url = args.server.rstrip('/') + result['url']
    
    # Output based on format
    if args.quiet or args.output == 'url':
        print(full_url)
    elif args.output == 'json':
        result['full_url'] = full_url
        print(json.dumps(result, indent=2))
    else:
        # Human-readable output
        print()
        print("╔═══════════════════════════════════════════════════════════╗")
        print("║         🔍 Rdfind Duplicate Planner - Upload Complete     ║")
        print("╠═══════════════════════════════════════════════════════════╣")
        print(f"║  📁 File: {file_path.name:<48} ║")
        print(f"║  📊 Duplicate Groups: {result['groups']:<36} ║")
        print(f"║  📋 Total Files: {result['total_files']:<41} ║")
        print(f"║  💾 Wasted Space: {format_size(result['wasted_space']):<40} ║")
        print("╠═══════════════════════════════════════════════════════════╣")
        print("║  📋 Share this link:                                      ║")
        print(f"║  {full_url:<59} ║")
        print("╚═══════════════════════════════════════════════════════════╝")
        print()


if __name__ == '__main__':
    main()
